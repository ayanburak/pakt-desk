//! file: crates/application/src/contracts.rs
//! importable: yes
//!
//! description: What the use cases need from the outside world.

// NOTE: The purpose of each contract is listed in docs/technical/arayuzler.md. A contract that
// changes its responsibility needs an architectural decision.

use crate::Failure;
use async_trait::async_trait;
use domain::{
    Account, AccountId, ApprovalMode, Checkpoint, Decision, Entry, EntryId, Fill, Job, Leftover, Operation, Progress, Project, ProjectId, Ruling, Session,
    SessionId, SessionKind, Tool, Usage,
};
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

/// Keeps the last known state of a task apart from the history of its tool.
pub trait CheckpointStore: Send + Sync {
    fn checkpoint(&self, session: &Session) -> Result<Option<Checkpoint>, Failure>;
    fn save_checkpoint(&self, session: &Session, checkpoint: &Checkpoint) -> Result<(), Failure>;
}

/// Keeps the decisions of every project with their history.
pub trait RulingStore: Send + Sync {
    /// Lists every decision, the newest first.
    fn rulings(&self, project: &ProjectId) -> Result<Vec<Ruling>, Failure>;
    /// Stores all of them or none.
    fn save_rulings(&self, project: &ProjectId, rulings: &[Ruling]) -> Result<(), Failure>;
}

/// Keeps the accounts the user added.
pub trait AccountStore: Send + Sync {
    /// Lists every account in the order of the user, also the removed ones.
    fn accounts(&self) -> Result<Vec<Account>, Failure>;
    /// A new account goes to the end of the order.
    fn save_account(&self, account: &Account) -> Result<(), Failure>;
    fn arrange(&self, order: &[AccountId]) -> Result<(), Failure>;
}

/// Finds the setups of AI tools on this computer. Nothing inside them is read.
pub trait AccountFinder: Send + Sync {
    /// Returns the settings folders and the tools they belong to.
    fn find(&self) -> Vec<(Tool, String)>;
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

/// Reports how much of an account is used up.
#[async_trait]
pub trait UsageReader: Send + Sync {
    /// Asks the tool without starting a model. Fails with usage_unsupported when it cannot tell.
    async fn usage(&self, home: &str, folder: &str) -> Result<Usage, Failure>;
}

/// Connects one AI tool to a session.
///
/// home is the settings folder of the account. Without it the tool uses the one it finds itself.
#[async_trait]
pub trait ProviderAdapter: CapabilityReader + UsageReader {
    /// Starts the tool and opens a conversation, or continues the one named by source.
    async fn open(&self, request: OpenRequest) -> Result<Connection, Failure>;

    /// Reads a stored conversation without starting a model.
    async fn history(&self, home: Option<&str>, folder: &str, source: &str) -> Result<Vec<PastItem>, Failure>;

    /// Tells whether read-only access is enforced and not only a request to the model.
    fn checks_safely(&self) -> bool;

    /// Tells whether a process belongs to the tool itself and is no command of the agent.
    fn is_helper(&self, process: &TaggedProcess) -> bool;
}

/// What an adapter needs to open a conversation.
#[derive(Debug, Clone)]
pub struct OpenRequest {
    pub session: SessionId,
    pub home: Option<String>,
    pub folder: String,
    pub source: Option<String>,
    /// A free ID for a new conversation, for tools that let the caller choose it.
    pub name: String,
    pub approvals: ApprovalMode,
    pub kind: SessionKind,
    pub access: Access,
    /// The conversation began with a read-only check, which the tool may have remembered.
    pub checked: bool,
    /// How the agent reaches the functions of the core.
    pub bridge: Option<Bridge>,
}

/// A program that offers the functions of the core to an agent over MCP.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bridge {
    pub program: String,
    pub arguments: Vec<String>,
    /// They carry a secret, so they never belong into a command line.
    pub variables: Vec<(String, String)>,
}

/// What an agent may do in the project folder.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Access {
    /// The approvals of the session decide.
    Normal,
    ReadOnly,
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
    /// How full the working memory of the model is.
    Filled(Fill),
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
    /// It belongs to a job of the core.
    pub job: bool,
    /// The tool whose agent started it.
    pub tool: Option<Tool>,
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

/// Runs long commands that outlive the agent and the core.
pub trait JobHost: Send + Sync {
    fn start(&self, session: &SessionId, id: &str, command: &str, folder: &str) -> Result<(), Failure>;
    /// Lists the jobs of a session, the oldest first.
    fn list(&self, session: &SessionId) -> Vec<Job>;
    /// Lists the sessions with a running job.
    fn running(&self) -> Vec<SessionId>;
    /// Asks a job to end and returns at once.
    fn stop(&self, session: &SessionId, id: &str);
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

// --- Setup of the tools ---

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResourceKind {
    Instructions,
    Settings,
    Skill,
    Hook,
    Mcp,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResourceState {
    On,
    Off,
    /// The rule of the tool is not known or depends on an answer given there.
    Unknown,
}

/// Where a resource belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    Account,
    /// Every account of the tool on this computer.
    Computer,
    Project,
    /// Supplied and replaced by the tool itself.
    BuiltIn,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fault {
    BrokenLink,
    /// The settings file cannot be read.
    Unreadable,
    /// The program of an MCP server is not installed.
    ProgramMissing,
}

/// Something an account is configured with. It is no proof that a model received it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Resource {
    pub kind: ResourceKind,
    pub name: String,
    /// The path the tool looks at.
    pub path: String,
    /// The real file behind links, missing when the link is broken.
    pub source: Option<String>,
    pub linked: bool,
    pub scope: Scope,
    pub state: ResourceState,
    /// The command of a hook or server without its secrets.
    pub detail: String,
    /// The file that turns it on and off, missing when the tool offers no switch.
    pub switch: Option<String>,
    pub editable: bool,
    pub fault: Option<Fault>,
}

/// Reads and changes the configuration of the tools. Every text has its secrets hidden.
pub trait ToolSetup: Send + Sync {
    /// Lists what an account uses, together with a project when one is named.
    fn resources(&self, account: &Account, project: Option<&Path>) -> Vec<Resource>;
    /// Reads a real file. Returns nothing when it does not exist.
    fn read(&self, path: &str) -> Result<Option<DiskText>, Failure>;
    /// Puts the secrets back, checks the form and replaces the whole file or nothing.
    fn write(&self, path: &str, text: &str, base: Option<&str>) -> Result<String, Failure>;
    /// Returns the text of the switch file with the resource turned on or off.
    fn switched(&self, tool: Tool, resource: &Resource, on: bool, text: &str) -> Result<String, Failure>;
}

/// A change the application made to a file of a tool, without its secrets.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Edit {
    /// The time in UTC.
    pub at: String,
    pub old: String,
}

/// Keeps earlier texts of changed files.
pub trait EditStore: Send + Sync {
    /// Lists the changes of a file, the newest first.
    fn edits(&self, path: &str) -> Result<Vec<Edit>, Failure>;
    fn save_edit(&self, path: &str, old: &str) -> Result<(), Failure>;
}

/// How a tool is installed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Install {
    /// The real program, missing when the tool is not installed.
    pub path: Option<String>,
    /// Installs or updates the tool. Missing when it was installed in a way of its own.
    pub command: Option<String>,
    /// The places a first installation is known to change. Empty for an installed tool.
    pub places: Vec<String>,
}

#[async_trait]
pub trait Installs: Send + Sync {
    fn install(&self, tool: Tool) -> Install;
    /// Asks the provider over the network for the newest version.
    async fn latest(&self, tool: Tool) -> Result<String, Failure>;
}
