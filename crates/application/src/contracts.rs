//! file: crates/application/src/contracts.rs
//! importable: yes
//!
//! description: What the use cases need from the outside world.

// NOTE: The purpose of each contract is listed in docs/technical/arayuzler.md. A contract that
// changes its responsibility needs an architectural decision.

use crate::Failure;
use async_trait::async_trait;
use domain::{ApprovalMode, Decision, Entry, EntryId, Leftover, Operation, Progress, Project, ProjectId, Session, SessionId, SessionKind, Tool};
use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;
use tokio::sync::mpsc::{Receiver, Sender};

// --- Storage ---

/// Keeps the list of known projects.
pub trait ProjectStore: Send + Sync {
    /// Finds the project registered for this folder.
    fn find(&self, path: &str) -> Result<Option<Project>, Failure>;
    fn save(&self, project: &Project) -> Result<(), Failure>;
    /// Lists known projects, the most recently opened first.
    fn recent(&self) -> Result<Vec<Project>, Failure>;
}

/// Keeps the sessions of every project and the steps inside them.
pub trait SessionStore: Send + Sync {
    /// Lists the sessions of a project, the most recently used first.
    fn sessions(&self, project: &ProjectId) -> Result<Vec<Session>, Failure>;
    fn save_session(&self, session: &Session) -> Result<(), Failure>;
    fn entries(&self, session: &Session) -> Result<Vec<Entry>, Failure>;
    /// Adds an entry at the end or replaces the one with the same ID.
    ///
    /// The answer text and command output stay in the history of the AI tool and are not stored.
    fn save_entry(&self, session: &Session, entry: &Entry) -> Result<(), Failure>;
}

/// Keeps text the user has not saved yet.
pub trait DraftStore: Send + Sync {
    /// Lists the paths that have a draft.
    fn drafts(&self, project: &ProjectId) -> Result<Vec<String>, Failure>;
    fn draft(&self, project: &ProjectId, path: &str) -> Result<Option<Draft>, Failure>;
    fn save_draft(&self, project: &ProjectId, path: &str, draft: &Draft) -> Result<(), Failure>;
    fn drop_draft(&self, project: &ProjectId, path: &str) -> Result<(), Failure>;
}

/// Unsaved text and the version of the file it began with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Draft {
    pub text: String,
    pub base: Option<String>,
}

// --- Files ---

/// Accesses the text files of a project. Paths are relative to its folder and cannot leave it.
pub trait ProjectFiles: Send + Sync {
    /// Lists the files people work with and leaves out ignored and generated ones.
    fn list(&self, root: &Path) -> Result<Vec<String>, Failure>;
    /// Returns nothing when the file does not exist.
    fn read(&self, root: &Path, path: &str) -> Result<Option<DiskText>, Failure>;
    /// Replaces the whole file or nothing and returns the new version.
    ///
    /// Fails with document_changed when the file is not the version named by base.
    fn write(&self, root: &Path, path: &str, text: &str, base: Option<&str>) -> Result<String, Failure>;
    /// Reads a file without understanding it, such as an image.
    fn bytes(&self, root: &Path, path: &str) -> Result<Vec<u8>, Failure>;
    /// Signals changes to files and to the state of the repository until the result is dropped.
    fn watch(&self, root: &Path, changed: Sender<()>) -> Result<Box<dyn Watch>, Failure>;
}

/// A running watch.
pub trait Watch: Send {
    /// Includes folders that were created since the last call.
    fn refresh(&mut self);
}

/// The content of a file. The version changes with every change of the content.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiskText {
    pub text: String,
    pub version: String,
}

// --- AI tool ---

/// Every AI tool the core can control.
pub type Adapters = HashMap<Tool, Arc<dyn ProviderAdapter>>;

/// Reports what the installed version of a tool supports.
#[async_trait]
pub trait CapabilityReader: Send + Sync {
    async fn capabilities(&self) -> Capabilities;
}

/// What the user should know before choosing a tool.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Capabilities {
    /// Missing when the tool is not installed.
    pub version: Option<String>,
    /// The version the adapter was tried with.
    pub tested: &'static str,
    /// Asking first also covers changes to files.
    pub asks_for_files: bool,
    /// A side question cannot read files, whatever the model wants.
    pub closed_questions: bool,
}

/// Connects one AI tool to a session.
#[async_trait]
pub trait ProviderAdapter: CapabilityReader {
    /// Starts the tool and opens a conversation, or continues the one named by source.
    async fn open(&self, request: OpenRequest) -> Result<Connection, Failure>;

    /// Reads a stored conversation without starting a model.
    async fn history(&self, folder: &str, source: &str) -> Result<Vec<PastItem>, Failure>;

    /// Tells whether a process belongs to the tool itself and is no command of the agent.
    fn is_helper(&self, process: &TaggedProcess) -> bool;
}

/// What an adapter needs to open a conversation.
#[derive(Debug, Clone)]
pub struct OpenRequest {
    pub session: SessionId,
    pub folder: String,
    pub source: Option<String>,
    pub approvals: ApprovalMode,
    pub kind: SessionKind,
}

/// An open conversation.
pub struct Connection {
    pub source: String,
    pub link: Arc<dyn AgentLink>,
    pub events: Receiver<AgentEvent>,
}

/// Controls an open conversation. Dropping the last reference ends the tool.
#[async_trait]
pub trait AgentLink: Send + Sync {
    /// Delivers a message and returns once the tool has acknowledged it.
    async fn send(&self, id: &EntryId, text: &str) -> Result<(), Failure>;
    async fn answer(&self, request: &str, decision: Decision) -> Result<(), Failure>;
    /// Asks the tool to stop its turn. The end arrives as an event.
    async fn interrupt(&self) -> Result<(), Failure>;
}

/// Something the AI tool reported.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AgentEvent {
    Text {
        item: String,
        text: String,
    },
    TextFinished {
        item: String,
        text: String,
    },
    CommandStarted {
        item: String,
        command: String,
    },
    CommandOutput {
        item: String,
        text: String,
    },
    CommandFinished {
        item: String,
        command: String,
        output: Option<String>,
        progress: Progress,
        exit_code: Option<i64>,
    },
    Files {
        item: String,
        paths: Vec<String>,
        progress: Progress,
    },
    Activity {
        item: String,
        label: String,
    },
    /// item names the step that waits for the answer.
    ApprovalAsked {
        request: String,
        item: Option<String>,
        operation: Operation,
        reason: Option<String>,
    },
    /// The request no longer needs an answer.
    ApprovalClosed {
        request: String,
    },
    ToolStartup {
        name: String,
        status: ToolStatus,
        detail: Option<String>,
    },
    Notice {
        code: &'static str,
        detail: String,
    },
    TurnEnded(TurnEnd),
    /// The tool process is gone.
    Closed {
        detail: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TurnEnd {
    Completed,
    Interrupted,
    Failed { code: &'static str, detail: String },
}

/// Startup state of an MCP server the AI tool uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolStatus {
    Starting,
    Ready,
    Failed,
}

/// A step found in the history of the AI tool.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PastItem {
    /// sent_as is the entry ID the message was delivered with. Tools that keep no such ID leave it out.
    User {
        sent_as: Option<String>,
    },
    Agent {
        item: String,
        text: String,
    },
    Command {
        item: String,
        output: String,
    },
}

// --- Processes ---

/// A running process that carries the tag of a session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaggedProcess {
    pub pid: u32,
    pub born: u64,
    pub name: String,
    pub program: Option<String>,
    pub command: String,
    /// Names of its environment variables. Values can be secret and are left out.
    pub variables: Vec<String>,
}

/// Finds and ends child processes.
///
/// Every process an agent starts inherits the tag of its session, which is how a command is
/// found again after its agent or even the core has gone.
#[async_trait]
pub trait ProcessHost: Send + Sync {
    fn tagged(&self, session: &SessionId) -> Vec<TaggedProcess>;
    /// Asks the processes to end and forces the ones that do not react.
    async fn terminate(&self, processes: &[Leftover]);
}

// --- Repository ---

/// Reads the Git repository of a project. Nothing here changes it.
///
/// A repository can name programs that Git runs, so the caller makes sure that it is trusted.
pub trait Repository: Send + Sync {
    /// Returns nothing for a folder outside a repository.
    fn status(&self, root: &Path) -> Result<Option<GitStatus>, Failure>;
    /// Lists commits, the newest first, and leaves out the given number of them.
    fn log(&self, root: &Path, skip: usize) -> Result<Vec<Commit>, Failure>;
    fn changes(&self, root: &Path, commit: &str) -> Result<Vec<FileChange>, Failure>;
    fn diff(&self, root: &Path, path: &str, side: &Side) -> Result<Patch, Failure>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GitStatus {
    /// Missing when no branch is checked out.
    pub branch: Option<String>,
    pub changes: Vec<FileChange>,
}

/// One changed file. A file with staged and further changes appears twice.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileChange {
    pub path: String,
    pub kind: ChangeKind,
    pub staged: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChangeKind {
    Added,
    Modified,
    Deleted,
    Renamed,
    Untracked,
    Conflicted,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Commit {
    pub id: String,
    pub author: String,
    /// Seconds since the first day of 1970 in UTC.
    pub time: i64,
    pub subject: String,
    /// Branches and tags that point here.
    pub refs: Vec<String>,
}

/// Which two states of a file are compared.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Side {
    Staged,
    Unstaged,
    Untracked,
    Commit(String),
}

/// A comparison in the unified form of Git.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Patch {
    pub text: String,
    /// The comparison was too long and its end is missing.
    pub cut: bool,
}
