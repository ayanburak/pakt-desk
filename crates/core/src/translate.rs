//! file: crates/core/src/translate.rs
//! importable: inside the crate
//!
//! description: Turns the records of the core into the published contract and back.

// NOTE: The two sides look alike today. They are kept apart so that a change inside the core
// does not silently change what clients receive.

use client as c;

/// Something that has a published form.
pub trait Out<T> {
    fn out(self) -> T;
}

pub fn out<T>(value: impl Out<T>) -> T {
    value.out()
}

fn all<A: Out<B>, B>(list: Vec<A>) -> Vec<B> {
    list.into_iter().map(out).collect()
}

// --- From the client ---

pub fn cursor(from: c::Cursor) -> application::Cursor {
    application::Cursor { stream: from.stream, seq: from.seq }
}

pub fn approvals(from: c::ApprovalMode) -> domain::ApprovalMode {
    match from {
        c::ApprovalMode::ToolSettings => domain::ApprovalMode::ToolSettings,
        c::ApprovalMode::AskFirst => domain::ApprovalMode::AskFirst,
    }
}

pub fn tool(from: c::Tool) -> domain::Tool {
    match from {
        c::Tool::Codex => domain::Tool::Codex,
        c::Tool::Claude => domain::Tool::Claude,
        c::Tool::Antigravity => domain::Tool::Antigravity,
    }
}

pub fn policy(from: c::QuotaPolicy) -> domain::QuotaPolicy {
    match from {
        c::QuotaPolicy::Ask => domain::QuotaPolicy::Ask,
        c::QuotaPolicy::Wait => domain::QuotaPolicy::Wait,
        c::QuotaPolicy::HandOff { order, other_tools } => {
            let order = match order {
                c::AccountOrder::SoonestReset => domain::AccountOrder::SoonestReset,
                c::AccountOrder::Listed => domain::AccountOrder::Listed,
            };
            domain::QuotaPolicy::HandOff { order, other_tools }
        }
    }
}

pub fn side(from: c::Side) -> application::contracts::Side {
    use application::contracts::Side;
    match from {
        c::Side::Staged => Side::Staged,
        c::Side::Unstaged => Side::Unstaged,
        c::Side::Untracked => Side::Untracked,
        c::Side::Commit { commit } => Side::Commit(commit),
    }
}

pub fn kind(from: c::SessionKind) -> domain::SessionKind {
    match from {
        c::SessionKind::Lead => domain::SessionKind::Lead,
        c::SessionKind::Question => domain::SessionKind::Question,
        c::SessionKind::Helper => domain::SessionKind::Helper,
    }
}

pub fn verdict(from: c::Verdict) -> application::Verdict {
    match from {
        c::Verdict::Approve { title, wording, document } => application::Verdict::Approve { title, wording, document },
        c::Verdict::Reject => application::Verdict::Reject,
    }
}

// --- To the client ---

impl Out<c::Ruling> for application::Listed {
    fn out(self) -> c::Ruling {
        let Self { ruling: r, intact } = self;
        let state = match r.state {
            domain::RulingState::Proposed => c::RulingState::Proposed,
            domain::RulingState::Active => c::RulingState::Active,
            domain::RulingState::Rejected => c::RulingState::Rejected,
            domain::RulingState::Superseded => c::RulingState::Superseded,
        };
        c::Ruling {
            id: r.id.0,
            session: r.session.0,
            title: r.title,
            wording: r.wording,
            document: r.document,
            response: r.response,
            question: r.question,
            reason: r.reason,
            replaces: r.replaces.map(|old| old.0),
            state,
            intact,
        }
    }
}

impl Out<c::Helper> for application::Helper {
    fn out(self) -> c::Helper {
        c::Helper { id: self.id.0, account: self.account, state: self.state.out(), answer: self.answer }
    }
}

impl Out<c::Fill> for domain::Fill {
    fn out(self) -> c::Fill {
        c::Fill { used: self.used, size: self.size }
    }
}

impl Out<c::Tool> for domain::Tool {
    fn out(self) -> c::Tool {
        match self {
            Self::Codex => c::Tool::Codex,
            Self::Claude => c::Tool::Claude,
            Self::Antigravity => c::Tool::Antigravity,
        }
    }
}

impl Out<c::Job> for domain::Job {
    fn out(self) -> c::Job {
        let (state, exit_code) = match self.state {
            domain::JobState::Running => (c::JobState::Running, None),
            domain::JobState::Finished(code) => (c::JobState::Finished, Some(code)),
            domain::JobState::Lost => (c::JobState::Lost, None),
        };
        c::Job { id: self.id, command: self.command, state, exit_code, output: self.output }
    }
}

impl Out<c::QuotaPolicy> for domain::QuotaPolicy {
    fn out(self) -> c::QuotaPolicy {
        match self {
            Self::Ask => c::QuotaPolicy::Ask,
            Self::Wait => c::QuotaPolicy::Wait,
            Self::HandOff { order, other_tools } => {
                let order = match order {
                    domain::AccountOrder::SoonestReset => c::AccountOrder::SoonestReset,
                    domain::AccountOrder::Listed => c::AccountOrder::Listed,
                };
                c::QuotaPolicy::HandOff { order, other_tools }
            }
        }
    }
}

impl Out<c::Account> for domain::Account {
    fn out(self) -> c::Account {
        c::Account { id: self.id.0, tool: self.tool.out(), name: self.name, home: self.home }
    }
}

impl Out<c::Setup> for (domain::Tool, String) {
    fn out(self) -> c::Setup {
        c::Setup { tool: self.0.out(), home: self.1 }
    }
}

impl Out<c::Usage> for domain::Usage {
    fn out(self) -> c::Usage {
        let windows = self.windows.into_iter().map(|w| c::UsageWindow { minutes: w.minutes, used: w.used, resets: w.resets }).collect();
        c::Usage { plan: self.plan, windows }
    }
}

impl Out<c::ToolInfo> for (domain::Tool, application::contracts::Capabilities) {
    fn out(self) -> c::ToolInfo {
        let (tool, can) = self;
        c::ToolInfo {
            tool: tool.out(),
            version: can.version,
            tested: can.tested.into(),
            asks_for_files: can.asks_for_files,
            closed_questions: can.closed_questions,
        }
    }
}

impl Out<c::AccountSetup> for (domain::Account, Vec<application::contracts::Resource>) {
    fn out(self) -> c::AccountSetup {
        c::AccountSetup { account: self.0.out(), resources: all(self.1) }
    }
}

impl Out<c::Resource> for application::contracts::Resource {
    fn out(self) -> c::Resource {
        c::Resource {
            kind: self.kind.out(),
            name: self.name,
            path: self.path,
            source: self.source,
            linked: self.linked,
            scope: self.scope.out(),
            state: self.state.out(),
            detail: self.detail,
            switch: self.switch.is_some(),
            editable: self.editable,
            fault: self.fault.map(out),
        }
    }
}

impl Out<c::ResourceKind> for application::contracts::ResourceKind {
    fn out(self) -> c::ResourceKind {
        match self {
            Self::Instructions => c::ResourceKind::Instructions,
            Self::Settings => c::ResourceKind::Settings,
            Self::Skill => c::ResourceKind::Skill,
            Self::Hook => c::ResourceKind::Hook,
            Self::Mcp => c::ResourceKind::Mcp,
        }
    }
}

impl Out<c::ResourceState> for application::contracts::ResourceState {
    fn out(self) -> c::ResourceState {
        match self {
            Self::On => c::ResourceState::On,
            Self::Off => c::ResourceState::Off,
            Self::Unknown => c::ResourceState::Unknown,
        }
    }
}

impl Out<c::Scope> for application::contracts::Scope {
    fn out(self) -> c::Scope {
        match self {
            Self::Account => c::Scope::Account,
            Self::Computer => c::Scope::Computer,
            Self::Project => c::Scope::Project,
            Self::BuiltIn => c::Scope::BuiltIn,
        }
    }
}

impl Out<c::Fault> for application::contracts::Fault {
    fn out(self) -> c::Fault {
        match self {
            Self::BrokenLink => c::Fault::BrokenLink,
            Self::Unreadable => c::Fault::Unreadable,
            Self::ProgramMissing => c::Fault::ProgramMissing,
        }
    }
}

impl Out<c::Response> for application::OpenedSetup {
    fn out(self) -> c::Response {
        let disk = self.disk.map(|d| c::DiskText { text: d.text, version: d.version });
        let edits = self.edits.into_iter().map(|e| c::Edit { at: e.at, old: e.old }).collect();
        c::Response::SetupFile { file: c::SetupFile { path: self.path, text: self.text, disk, reach: self.reach, edits } }
    }
}

impl Out<c::Install> for (domain::Tool, application::contracts::Install) {
    fn out(self) -> c::Install {
        c::Install { tool: self.0.out(), path: self.1.path, command: self.1.command, places: self.1.places }
    }
}

impl Out<c::GitStatus> for application::contracts::GitStatus {
    fn out(self) -> c::GitStatus {
        c::GitStatus { branch: self.branch, changes: all(self.changes) }
    }
}

impl Out<c::FileChange> for application::contracts::FileChange {
    fn out(self) -> c::FileChange {
        c::FileChange { path: self.path, kind: self.kind.out(), staged: self.staged }
    }
}

impl Out<c::ChangeKind> for application::contracts::ChangeKind {
    fn out(self) -> c::ChangeKind {
        match self {
            Self::Added => c::ChangeKind::Added,
            Self::Modified => c::ChangeKind::Modified,
            Self::Deleted => c::ChangeKind::Deleted,
            Self::Renamed => c::ChangeKind::Renamed,
            Self::Untracked => c::ChangeKind::Untracked,
            Self::Conflicted => c::ChangeKind::Conflicted,
        }
    }
}

impl Out<c::Commit> for application::contracts::Commit {
    fn out(self) -> c::Commit {
        c::Commit { id: self.id, author: self.author, time: self.time, subject: self.subject, refs: self.refs }
    }
}

impl Out<c::SessionKind> for domain::SessionKind {
    fn out(self) -> c::SessionKind {
        match self {
            Self::Lead => c::SessionKind::Lead,
            Self::Question => c::SessionKind::Question,
            Self::Helper => c::SessionKind::Helper,
        }
    }
}

impl Out<c::Document> for application::Document {
    fn out(self) -> c::Document {
        c::Document { path: self.path, draft: self.draft }
    }
}

impl Out<c::Response> for application::Opened {
    fn out(self) -> c::Response {
        let disk = self.disk.map(|d| c::DiskText { text: d.text, version: d.version });
        c::Response::Document { disk, draft: self.draft.map(|d| c::Draft { text: d.text, base: d.base }) }
    }
}

impl Out<c::ErrorInfo> for application::Failure {
    fn out(self) -> c::ErrorInfo {
        c::ErrorInfo { code: self.code.into(), detail: self.detail, retry: self.retry }
    }
}

impl Out<c::Cursor> for application::Cursor {
    fn out(self) -> c::Cursor {
        c::Cursor { stream: self.stream, seq: self.seq }
    }
}

impl Out<c::Project> for domain::Project {
    fn out(self) -> c::Project {
        c::Project { id: self.id.0, path: self.path, name: self.name }
    }
}

impl Out<c::Session> for domain::Session {
    fn out(self) -> c::Session {
        c::Session {
            id: self.id.0,
            tool: self.tool.out(),
            account: self.account.map(|a| a.0),
            title: self.title,
            state: self.state.out(),
            kind: self.kind.out(),
            origin: self.origin,
            parent: self.parent.map(|p| p.0),
            policy: self.policy.out(),
        }
    }
}

impl Out<c::Leftover> for domain::Leftover {
    fn out(self) -> c::Leftover {
        c::Leftover { pid: self.pid, command: self.command }
    }
}

impl Out<c::View> for application::View {
    fn out(self) -> c::View {
        c::View { state: self.state.out(), entries: all(self.entries), leftovers: all(self.leftovers), fill: self.fill.map(out) }
    }
}

impl Out<c::Entry> for domain::Entry {
    fn out(self) -> c::Entry {
        let job = application::job_of(&self).map(Into::into);
        c::Entry { id: self.id.0, body: self.body.out(), job }
    }
}

impl Out<c::Body> for domain::Body {
    fn out(self) -> c::Body {
        match self {
            Self::User { text, delivery } => c::Body::User { text, delivery: delivery.out() },
            Self::Agent { text, finished } => c::Body::Agent { text, finished },
            Self::Command { command, output, progress, exit_code } => c::Body::Command { command, output, progress: progress.out(), exit_code },
            Self::Files { paths, progress } => c::Body::Files { paths, progress: progress.out() },
            Self::Activity { label } => c::Body::Activity { label },
            Self::Approval(a) => c::Body::Approval { operation: a.operation.out(), reason: a.reason, decision: a.decision.map(out) },
            Self::Notice { code, detail } => c::Body::Notice { code, detail },
            Self::Handoff { from, to, progress, detail } => c::Body::Handoff { from, to, progress: progress.out(), detail },
            Self::Helper { session, account, task, progress } => c::Body::Helper { session: session.0, account, task, progress: progress.out() },
        }
    }
}

impl Out<c::Operation> for domain::Operation {
    fn out(self) -> c::Operation {
        match self {
            Self::Command { command, folder } => c::Operation::Command { command, folder },
            Self::Files { paths } => c::Operation::Files { paths },
            Self::Helper { account, tool, task } => c::Operation::Helper { account, tool: tool.out(), task },
            Self::Other { name, detail } => c::Operation::Other { name, detail },
        }
    }
}

impl Out<c::SessionEvent> for application::Event {
    fn out(self) -> c::SessionEvent {
        c::SessionEvent { session: self.session.0, seq: self.seq, change: self.change.out() }
    }
}

impl Out<c::Change> for application::Change {
    fn out(self) -> c::Change {
        match self {
            Self::Entry(entry) => c::Change::Entry { entry: entry.out() },
            Self::Text { entry, text } => c::Change::Text { entry: entry.0, text },
            Self::State(state) => c::Change::State { state: state.out() },
            Self::Leftovers(list) => c::Change::Leftovers { leftovers: all(list) },
            Self::Filled(fill) => c::Change::Filled { fill: fill.out() },
            Self::Tool { name, status, detail } => c::Change::Tool { name, status: status.out(), detail },
        }
    }
}

impl Out<c::SessionState> for domain::SessionState {
    fn out(self) -> c::SessionState {
        match self {
            Self::Starting => c::SessionState::Starting,
            Self::Ready => c::SessionState::Ready,
            Self::Working => c::SessionState::Working,
            Self::AwaitingApproval => c::SessionState::AwaitingApproval,
            Self::AwaitingQuota => c::SessionState::AwaitingQuota,
            Self::HandingOff => c::SessionState::HandingOff,
            Self::Interrupted => c::SessionState::Interrupted,
            Self::Failed => c::SessionState::Failed,
            Self::Ended => c::SessionState::Ended,
        }
    }
}

impl Out<c::Delivery> for domain::Delivery {
    fn out(self) -> c::Delivery {
        match self {
            Self::Pending => c::Delivery::Pending,
            Self::Delivered => c::Delivery::Delivered,
            Self::Failed => c::Delivery::Failed,
            Self::Unknown => c::Delivery::Unknown,
        }
    }
}

impl Out<c::Progress> for domain::Progress {
    fn out(self) -> c::Progress {
        match self {
            Self::Waiting => c::Progress::Waiting,
            Self::Running => c::Progress::Running,
            Self::Completed => c::Progress::Completed,
            Self::Failed => c::Progress::Failed,
            Self::Declined => c::Progress::Declined,
            Self::Unknown => c::Progress::Unknown,
        }
    }
}

impl Out<c::Decision> for domain::Decision {
    fn out(self) -> c::Decision {
        match self {
            Self::Accepted => c::Decision::Accepted,
            Self::Declined => c::Decision::Declined,
            Self::Expired => c::Decision::Expired,
        }
    }
}

impl Out<c::ToolStatus> for application::contracts::ToolStatus {
    fn out(self) -> c::ToolStatus {
        match self {
            Self::Starting => c::ToolStatus::Starting,
            Self::Ready => c::ToolStatus::Ready,
            Self::Failed => c::ToolStatus::Failed,
        }
    }
}
