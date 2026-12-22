//! file: crates/application/src/contracts.rs
//! importable: yes
//!
//! description: What the use cases need from the outside world.

// NOTE: The purpose of each contract is listed in docs/technical/arayuzler.md. A contract that
// changes its responsibility needs an architectural decision.

use crate::Failure;
use async_trait::async_trait;
use domain::{ApprovalMode, Decision, Entry, EntryId, Leftover, Operation, Progress, Project, ProjectId, Session, SessionId};
use std::sync::Arc;
use tokio::sync::mpsc::Receiver;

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

// --- AI tool ---

/// Connects one AI tool to a session.
#[async_trait]
pub trait ProviderAdapter: Send + Sync {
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
    /// sent_as is the entry ID the message was delivered with.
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
