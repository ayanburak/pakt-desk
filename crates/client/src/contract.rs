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
pub const CONTRACT: u32 = 7;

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
    /// Lists the accounts the user added and the setups that could be added.
    ListAccounts,
    AddAccount {
        tool: Tool,
        home: String,
        name: String,
    },
    RenameAccount {
        account: String,
        name: String,
    },
    /// Forgets an account in the application. The sign-in of the tool stays.
    RemoveAccount {
        account: String,
    },
    ArrangeAccounts {
        accounts: Vec<String>,
    },
    /// Asks the tool how much of an account is used up. The answer may come after later ones.
    ReadUsage {
        account: String,
        fresh: bool,
    },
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
    /// first is sent as soon as the agent is ready. Without an account the tool uses its own setup.
    StartSession {
        project: String,
        tool: Tool,
        account: Option<String>,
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
    /// Chooses what happens when the account is used up.
    SetQuotaPolicy {
        session: String,
        policy: QuotaPolicy,
    },
    /// Stops a job for the user.
    StopJob {
        session: String,
        job: String,
    },
    /// Lists the decisions of a project, the newest first.
    ListDecisions {
        project: String,
    },
    /// Follows the answer of the user to a proposed decision.
    SettleDecision {
        project: String,
        decision: String,
        verdict: Verdict,
    },
    /// Every request with a key comes from an agent. The key names its session.
    ProposeDecision {
        key: String,
        title: String,
        wording: String,
        /// Words of the user that the proposal rests on.
        quote: String,
        document: String,
        reason: Option<String>,
        replaces: Option<String>,
    },
    ReadDecisions {
        key: String,
    },
    HelperAccounts {
        key: String,
    },
    /// Answered once the user has decided.
    StartHelper {
        key: String,
        task: String,
        account: Option<String>,
    },
    ListHelpers {
        key: String,
    },
    /// Answered when the helper stops working, or after a while when it still works.
    WaitForHelper {
        key: String,
        helper: String,
    },
    EndHelper {
        key: String,
        helper: String,
    },
    StartJob {
        key: String,
        command: String,
    },
    ListJobs {
        key: String,
    },
    /// Answered when the job ends, or after a while when it still runs.
    WaitForJob {
        key: String,
        job: String,
    },
    EndJob {
        key: String,
        job: String,
    },
    /// Moves a session that does not work right now to another account.
    HandOff {
        session: String,
        account: String,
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
    /// Lists what every account uses in a project.
    ListSetup {
        project: String,
    },
    /// Opens a file that an account uses. Secrets are hidden in every text.
    OpenSetup {
        project: String,
        path: String,
    },
    /// Prepares turning a resource on or off. The answer is saved like any other change.
    SwitchSetup {
        project: String,
        account: String,
        name: String,
        path: String,
        on: bool,
    },
    SaveSetup {
        project: String,
        path: String,
        text: String,
        base: Option<String>,
    },
    ListInstalls,
    /// Asks the provider over the network. The answer may come after later ones.
    LatestVersion {
        tool: Tool,
    },
    /// Runs the command the user has seen and approved.
    RunInstall {
        tool: Tool,
        command: String,
    },
    StopInstall {
        run: String,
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
    Jobs {
        jobs: Vec<Job>,
    },
    Decisions {
        decisions: Vec<Ruling>,
    },
    Helpers {
        helpers: Vec<Helper>,
    },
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
    Accounts {
        accounts: Vec<Account>,
        found: Vec<Setup>,
    },
    Usage {
        usage: Usage,
    },
    Setup {
        accounts: Vec<AccountSetup>,
    },
    SetupFile {
        file: SetupFile,
    },
    /// runs holds the installations of the last weeks, the oldest first.
    Installs {
        installs: Vec<Install>,
        runs: Vec<Job>,
    },
    Version {
        version: String,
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
    pub account: Option<String>,
    pub title: String,
    pub state: SessionState,
    pub kind: SessionKind,
    pub origin: Option<String>,
    /// The session whose agent asked for this helper.
    pub parent: Option<String>,
    pub policy: QuotaPolicy,
}

/// A project decision. The product calls it a decision, that name already belongs to approvals.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct Ruling {
    pub id: String,
    pub session: String,
    pub title: String,
    pub wording: String,
    pub document: String,
    /// The message of the user, word for word.
    pub response: String,
    /// What the agent had said before that message.
    pub question: Option<String>,
    pub reason: Option<String>,
    pub replaces: Option<String>,
    pub state: RulingState,
    /// False when an active decision reads differently in its document.
    pub intact: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum RulingState {
    Proposed,
    Active,
    Rejected,
    Superseded,
}

/// The user may change the text before approving it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "is", rename_all = "snake_case")]
pub enum Verdict {
    Approve { title: String, wording: String, document: String },
    Reject,
}

/// What an agent learns about its helper.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct Helper {
    pub id: String,
    pub account: String,
    pub state: SessionState,
    /// The last answer once the helper has stopped working.
    pub answer: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct Job {
    pub id: String,
    pub command: String,
    pub state: JobState,
    /// Known once the job has finished.
    pub exit_code: Option<i32>,
    /// The end of its output.
    pub output: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum JobState {
    Running,
    Finished,
    /// It is gone without an exit code, its outcome is unknown.
    Lost,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "when", rename_all = "snake_case")]
pub enum QuotaPolicy {
    Ask,
    Wait,
    HandOff { order: AccountOrder, other_tools: bool },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum AccountOrder {
    SoonestReset,
    Listed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum Tool {
    Codex,
    Claude,
    Antigravity,
}

/// A sign-in of an AI tool. home is its settings folder.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct Account {
    pub id: String,
    pub tool: Tool,
    pub name: String,
    pub home: String,
}

/// A settings folder found on this computer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct Setup {
    pub tool: Tool,
    pub home: String,
}

/// What an account uses. It is configured this way, which is no proof that a model received it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct AccountSetup {
    pub account: Account,
    pub resources: Vec<Resource>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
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
    /// The command of a hook or server.
    pub detail: String,
    /// False when the tool offers no switch.
    pub switch: bool,
    pub editable: bool,
    pub fault: Option<Fault>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum ResourceKind {
    Instructions,
    Settings,
    Skill,
    Hook,
    Mcp,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum ResourceState {
    On,
    Off,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum Scope {
    Account,
    /// Every account of the tool on this computer.
    Computer,
    Project,
    /// Supplied and replaced by the tool itself.
    BuiltIn,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum Fault {
    BrokenLink,
    Unreadable,
    ProgramMissing,
}

/// A file of a tool before a change.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct SetupFile {
    pub path: String,
    /// The text to start from. It differs from the disk when a switch prepared a change.
    pub text: String,
    /// Missing when the file does not exist yet.
    pub disk: Option<DiskText>,
    /// The names of the accounts that use the file.
    pub reach: Vec<String>,
    pub edits: Vec<Edit>,
}

/// An earlier text of a file and the time in UTC at which it was replaced.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct Edit {
    pub at: String,
    pub old: String,
}

/// How a tool is installed. Without a path it is missing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct Install {
    pub tool: Tool,
    pub path: Option<String>,
    /// Installs or updates it. Missing when it was installed in a way of its own.
    pub command: Option<String>,
    /// The places a first installation is known to change. Empty for an installed tool.
    pub places: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct Usage {
    pub plan: Option<String>,
    pub windows: Vec<UsageWindow>,
}

/// A limit that starts over after some time. used is in percent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct UsageWindow {
    pub minutes: u32,
    pub used: u32,
    /// Seconds since the first day of 1970 in UTC.
    #[ts(type = "number | null")]
    pub resets: Option<i64>,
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
    Helper,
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
    AwaitingQuota,
    HandingOff,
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
    pub fill: Option<Fill>,
}

/// How many tokens the working memory of a conversation holds, as reported by its tool.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct Fill {
    #[ts(type = "number")]
    pub used: u64,
    #[ts(type = "number")]
    pub size: u64,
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
    /// The job a command step shows.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub job: Option<String>,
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
    /// detail is what the new agent found. Without to no account has been chosen yet.
    Handoff {
        from: String,
        to: String,
        progress: Progress,
        detail: String,
    },
    /// Another agent works on a part of the task in the named session.
    Helper {
        session: String,
        account: String,
        task: String,
        progress: Progress,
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
    Helper { account: String, tool: Tool, task: String },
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
    /// The list of sessions changed without a request of this client.
    Sessions {
        project: String,
    },
    Decisions {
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
    Filled {
        fill: Fill,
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
        add!(Ruling, RulingState, Verdict, Helper, Fill, Job, JobState, QuotaPolicy, AccountOrder, Account, Setup, Usage, UsageWindow);
        add!(AccountSetup, Resource, ResourceKind, ResourceState, Scope, Fault, SetupFile, Edit, Install);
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
