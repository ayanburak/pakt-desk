//! file: crates/client/src/contract.rs
//! importable: yes
//!
//! A client sends Call lines and reads Frame lines. The first call must be hello.
//!
//! description: Every message between the core and its clients.

// NOTE: The TypeScript form in ui/shared/contract.ts is generated from this file. Running the
// tests of this crate with UPDATE_CONTRACT set to 1 writes it again. A change that an older
// client would misread raises CONTRACT.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Version both sides must share.
pub const CONTRACT: u32 = 3;

// --- Frames ---

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Call {
    pub id: u64,
    pub request: Request,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "frame", rename_all = "snake_case")]
pub enum Frame {
    Reply { id: u64, reply: Reply },
    Event { event: Event },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Reply {
    Ok(Response),
    Error(ErrorInfo),
}

/// A failed request. The interface translates code and shows detail on demand.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ErrorInfo {
    pub code: String,
    pub detail: String,
    pub retry: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(tag = "method", rename_all = "snake_case")]
pub enum Request {
    Hello {
        contract: u32,
    },
    /// Asks the core to leave once its work is done, or to stop that work. A newer client sends it
    /// before hello, so its form never changes.
    Retire {
        stop: bool,
    },
    /// Lists the sessions of all projects that work right now.
    ListActive,
    /// Stops the work of every session.
    StopAll,
    ListTools,
    RecentProjects,
    OpenProject {
        path: String,
    },
    TrustProject {
        project: String,
    },
    CloseProject {
        project: String,
    },
    ListSessions {
        project: String,
    },
    /// first is sent as soon as the agent is ready.
    StartSession {
        project: String,
        tool: Tool,
        approvals: ApprovalMode,
        kind: SessionKind,
        origin: Option<String>,
        first: Option<String>,
    },
    Attach {
        project: String,
        session: String,
        after: Option<Cursor>,
    },
    Detach {
        session: String,
    },
    Send {
        session: String,
        text: String,
    },
    Answer {
        session: String,
        entry: String,
        accept: bool,
    },
    Stop {
        session: String,
    },
    Terminate {
        session: String,
    },
    Retry {
        session: String,
    },
    End {
        session: String,
    },
    /// Lists the files of the project, also the ones that are no text.
    ListDocuments {
        project: String,
    },
    /// Reads a file that is no text, such as an image.
    ReadBytes {
        project: String,
        path: String,
    },
    /// Reports later changes through documents events.
    WatchDocuments {
        project: String,
    },
    OpenDocument {
        project: String,
        path: String,
    },
    /// base is the version the edit began with and missing for a file that does not exist.
    SaveDocument {
        project: String,
        path: String,
        text: String,
        base: Option<String>,
    },
    SaveDraft {
        project: String,
        path: String,
        text: String,
        base: Option<String>,
    },
    DropDraft {
        project: String,
        path: String,
    },
    GitStatus {
        project: String,
    },
    /// Lists commits, the newest first, and leaves out the first ones.
    GitLog {
        project: String,
        skip: u32,
    },
    GitCommit {
        project: String,
        commit: String,
    },
    GitDiff {
        project: String,
        path: String,
        side: Side,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Response {
    Done,
    Projects {
        projects: Vec<Project>,
    },
    Project {
        project: Project,
        trusted: bool,
    },
    Sessions {
        sessions: Vec<Session>,
    },
    Session {
        session: Session,
    },
    Documents {
        documents: Vec<Document>,
    },
    /// Without disk the file does not exist.
    Document {
        disk: Option<DiskText>,
        draft: Option<Draft>,
    },
    Saved {
        version: String,
    },
    /// The content in base64.
    Bytes {
        data: String,
    },
    /// busy is true while the core still finishes its work.
    Retiring {
        busy: bool,
    },
    Tools {
        tools: Vec<ToolInfo>,
    },
    /// status is missing for a folder outside a repository.
    GitStatus {
        status: Option<GitStatus>,
    },
    GitLog {
        commits: Vec<Commit>,
    },
    GitChanges {
        changes: Vec<FileChange>,
    },
    /// cut means that the end of a long comparison is missing.
    GitDiff {
        patch: String,
        cut: bool,
    },
    /// view is missing when the events alone bring the client up to date.
    Attached {
        cursor: Cursor,
        view: Option<View>,
        missed: Vec<SessionEvent>,
    },
}

// --- Records ---

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct Project {
    pub id: String,
    pub path: String,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct Session {
    pub id: String,
    pub tool: Tool,
    pub title: String,
    pub state: SessionState,
    pub kind: SessionKind,
    pub origin: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum Tool {
    Codex,
    Claude,
    Antigravity,
}

/// What to know before choosing a tool. Without a version it is not installed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ToolInfo {
    pub tool: Tool,
    pub version: Option<String>,
    /// The version the application was tried with.
    pub tested: String,
    pub asks_for_files: bool,
    pub closed_questions: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum SessionKind {
    Lead,
    Question,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct Document {
    pub path: String,
    pub draft: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct DiskText {
    pub text: String,
    pub version: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct Draft {
    pub text: String,
    pub base: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum ApprovalMode {
    ToolSettings,
    AskFirst,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum SessionState {
    Starting,
    Ready,
    Working,
    AwaitingApproval,
    Interrupted,
    Failed,
    Ended,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct Cursor {
    pub stream: String,
    #[ts(type = "number")]
    pub seq: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct View {
    pub state: SessionState,
    pub entries: Vec<Entry>,
    pub leftovers: Vec<Leftover>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct Leftover {
    pub pid: u32,
    pub command: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct Entry {
    pub id: String,
    pub body: Body,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Body {
    User {
        text: String,
        delivery: Delivery,
    },
    Agent {
        text: Option<String>,
        finished: bool,
    },
    Command {
        command: String,
        output: String,
        progress: Progress,
        #[ts(type = "number | null")]
        exit_code: Option<i64>,
    },
    Files {
        paths: Vec<String>,
        progress: Progress,
    },
    Activity {
        label: String,
    },
    Approval {
        operation: Operation,
        reason: Option<String>,
        decision: Option<Decision>,
    },
    Notice {
        code: String,
        detail: String,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum Delivery {
    Pending,
    Delivered,
    Failed,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum Progress {
    Waiting,
    Running,
    Completed,
    Failed,
    Declined,
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Operation {
    Command { command: String, folder: Option<String> },
    Files { paths: Vec<String> },
    Other { name: String, detail: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum Decision {
    Accepted,
    Declined,
    Expired,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct GitStatus {
    /// Missing when no branch is checked out.
    pub branch: Option<String>,
    pub changes: Vec<FileChange>,
}

/// A file with staged and further changes appears twice.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct FileChange {
    pub path: String,
    pub kind: ChangeKind,
    pub staged: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum ChangeKind {
    Added,
    Modified,
    Deleted,
    Renamed,
    Untracked,
    Conflicted,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct Commit {
    pub id: String,
    pub author: String,
    /// Seconds since the first day of 1970 in UTC.
    #[ts(type = "number")]
    pub time: i64,
    pub subject: String,
    pub refs: Vec<String>,
}

/// Which two states of a file a comparison shows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "of", rename_all = "snake_case")]
pub enum Side {
    Staged,
    Unstaged,
    Untracked,
    Commit { commit: String },
}

// --- Events ---

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "about", rename_all = "snake_case")]
pub enum Event {
    Session(SessionEvent),
    /// A document or folder of the project changed on disk.
    Documents {
        project: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct SessionEvent {
    pub session: String,
    #[ts(type = "number")]
    pub seq: u64,
    pub change: Change,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Change {
    Entry {
        entry: Entry,
    },
    Text {
        entry: String,
        text: String,
    },
    State {
        state: SessionState,
    },
    Leftovers {
        leftovers: Vec<Leftover>,
    },
    Tool {
        name: String,
        status: ToolStatus,
        detail: Option<String>,
    },
    /// The core dropped this client because it read too slowly. It has to attach again.
    Lost,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum ToolStatus {
    Starting,
    Ready,
    Failed,
}

#[cfg(test)]
mod tests {
    use super::*;

    // One list keeps the generated file in a stable order.
    fn typescript() -> String {
        let config = ts_rs::Config::default();
        let mut file = String::from("// Generated from crates/client/src/contract.rs. Do not edit by hand.\n");
        macro_rules! add {
            ($($name:ty),*) => { $(file.push_str(&format!("\nexport {}\n", <$name>::decl(&config)));)* };
        }
        add!(Event, Tool, ToolInfo, GitStatus, FileChange, ChangeKind, Commit, Side, SessionKind, Document, DiskText, Draft);
        add!(ErrorInfo, Request, Response, Project, Session, ApprovalMode, SessionState, Cursor, View, Leftover, Entry);
        add!(Body, Delivery, Progress, Operation, Decision, SessionEvent, Change, ToolStatus);
        file
    }

    #[test]
    fn the_generated_types_are_current() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../ui/shared/contract.ts");
        if std::env::var_os("UPDATE_CONTRACT").is_some() {
            std::fs::write(path, typescript()).unwrap();
        }
        assert!(std::fs::read_to_string(path).unwrap_or_default() == typescript(), "run the tests of the client crate with UPDATE_CONTRACT=1");
    }
}
