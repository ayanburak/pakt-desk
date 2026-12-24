// Generated from crates/client/src/contract.rs. Do not edit by hand.

export type Ruling = { id: string, session: string, title: string, wording: string, document: string, 
/**
 * The message of the user, word for word.
 */
response: string, 
/**
 * What the agent had said before that message.
 */
question: string | null, reason: string | null, replaces: string | null, state: RulingState, 
/**
 * False when an active decision reads differently in its document.
 */
intact: boolean, };

export type RulingState = "proposed" | "active" | "rejected" | "superseded";

export type Verdict = { "is": "approve", title: string, wording: string, document: string, } | { "is": "reject" };

export type Helper = { id: string, account: string, state: SessionState, 
/**
 * The last answer once the helper has stopped working.
 */
answer: string | null, };

export type Fill = { used: number, size: number, };

export type Job = { id: string, command: string, state: JobState, 
/**
 * Known once the job has finished.
 */
exit_code: number | null, 
/**
 * The end of its output.
 */
output: string, };

export type JobState = "running" | "finished" | "lost";

export type QuotaPolicy = { "when": "ask" } | { "when": "wait" } | { "when": "hand_off", order: AccountOrder, other_tools: boolean, };

export type AccountOrder = "soonest_reset" | "listed";

export type Account = { id: string, tool: Tool, name: string, home: string, };

export type Setup = { tool: Tool, home: string, };

export type Usage = { plan: string | null, windows: Array<UsageWindow>, };

export type UsageWindow = { minutes: number, used: number, 
/**
 * Seconds since the first day of 1970 in UTC.
 */
resets: number | null, };

export type AccountSetup = { account: Account, resources: Array<Resource>, };

export type Resource = { kind: ResourceKind, name: string, 
/**
 * The path the tool looks at.
 */
path: string, 
/**
 * The real file behind links, missing when the link is broken.
 */
source: string | null, linked: boolean, scope: Scope, state: ResourceState, 
/**
 * The command of a hook or server.
 */
detail: string, 
/**
 * False when the tool offers no switch.
 */
switch: boolean, editable: boolean, fault: Fault | null, };

export type ResourceKind = "instructions" | "settings" | "skill" | "hook" | "mcp";

export type ResourceState = "on" | "off" | "unknown";

export type Scope = "account" | "computer" | "project" | "built_in";

export type Fault = "broken_link" | "unreadable" | "program_missing";

export type SetupFile = { path: string, 
/**
 * The text to start from. It differs from the disk when a switch prepared a change.
 */
text: string, 
/**
 * Missing when the file does not exist yet.
 */
disk: DiskText | null, 
/**
 * The names of the accounts that use the file.
 */
reach: Array<string>, edits: Array<Edit>, };

export type Edit = { at: string, old: string, };

export type Install = { tool: Tool, path: string | null, 
/**
 * Installs or updates it. Missing when it was installed in a way of its own.
 */
command: string | null, 
/**
 * The places a first installation is known to change. Empty for an installed tool.
 */
places: Array<string>, };

export type Event = { "about": "session" } & SessionEvent | { "about": "documents", project: string, } | { "about": "sessions", project: string, } | { "about": "decisions", project: string, };

export type Tool = "codex" | "claude" | "antigravity";

export type ToolInfo = { tool: Tool, version: string | null, 
/**
 * The version the application was tried with.
 */
tested: string, asks_for_files: boolean, closed_questions: boolean, };

export type GitStatus = { 
/**
 * Missing when no branch is checked out.
 */
branch: string | null, changes: Array<FileChange>, };

export type FileChange = { path: string, kind: ChangeKind, staged: boolean, };

export type ChangeKind = "added" | "modified" | "deleted" | "renamed" | "untracked" | "conflicted";

export type Commit = { id: string, author: string, 
/**
 * Seconds since the first day of 1970 in UTC.
 */
time: number, subject: string, refs: Array<string>, };

export type Side = { "of": "staged" } | { "of": "unstaged" } | { "of": "untracked" } | { "of": "commit", commit: string, };

export type SessionKind = "lead" | "question" | "helper";

export type Document = { path: string, draft: boolean, };

export type DiskText = { text: string, version: string, };

export type Draft = { text: string, base: string | null, };

export type ErrorInfo = { code: string, detail: string, retry: boolean, };

export type Request = { "method": "hello", contract: number, } | { "method": "retire", stop: boolean, } | { "method": "list_active" } | { "method": "stop_all" } | { "method": "list_tools" } | { "method": "list_accounts" } | { "method": "add_account", tool: Tool, home: string, name: string, } | { "method": "rename_account", account: string, name: string, } | { "method": "remove_account", account: string, } | { "method": "arrange_accounts", accounts: Array<string>, } | { "method": "read_usage", account: string, fresh: boolean, } | { "method": "recent_projects" } | { "method": "open_project", path: string, } | { "method": "trust_project", project: string, } | { "method": "close_project", project: string, } | { "method": "list_sessions", project: string, } | { "method": "start_session", project: string, tool: Tool, account: string | null, approvals: ApprovalMode, kind: SessionKind, origin: string | null, first: string | null, } | { "method": "attach", project: string, session: string, after: Cursor | null, } | { "method": "detach", session: string, } | { "method": "send", session: string, text: string, } | { "method": "answer", session: string, entry: string, accept: boolean, } | { "method": "stop", session: string, } | { "method": "terminate", session: string, } | { "method": "retry", session: string, } | { "method": "end", session: string, } | { "method": "set_quota_policy", session: string, policy: QuotaPolicy, } | { "method": "stop_job", session: string, job: string, } | { "method": "list_decisions", project: string, } | { "method": "settle_decision", project: string, decision: string, verdict: Verdict, } | { "method": "propose_decision", key: string, title: string, wording: string, 
/**
 * Words of the user that the proposal rests on.
 */
quote: string, document: string, reason: string | null, replaces: string | null, } | { "method": "read_decisions", key: string, } | { "method": "helper_accounts", key: string, } | { "method": "start_helper", key: string, task: string, account: string | null, } | { "method": "list_helpers", key: string, } | { "method": "wait_for_helper", key: string, helper: string, } | { "method": "end_helper", key: string, helper: string, } | { "method": "start_job", key: string, command: string, } | { "method": "list_jobs", key: string, } | { "method": "wait_for_job", key: string, job: string, } | { "method": "end_job", key: string, job: string, } | { "method": "hand_off", session: string, account: string, } | { "method": "list_documents", project: string, } | { "method": "read_bytes", project: string, path: string, } | { "method": "watch_documents", project: string, } | { "method": "open_document", project: string, path: string, } | { "method": "save_document", project: string, path: string, text: string, base: string | null, } | { "method": "save_draft", project: string, path: string, text: string, base: string | null, } | { "method": "drop_draft", project: string, path: string, } | { "method": "list_setup", project: string, } | { "method": "open_setup", project: string, path: string, } | { "method": "switch_setup", project: string, account: string, name: string, path: string, on: boolean, } | { "method": "save_setup", project: string, path: string, text: string, base: string | null, } | { "method": "list_installs" } | { "method": "latest_version", tool: Tool, } | { "method": "run_install", tool: Tool, command: string, } | { "method": "stop_install", run: string, } | { "method": "git_status", project: string, } | { "method": "git_log", project: string, skip: number, } | { "method": "git_commit", project: string, commit: string, } | { "method": "git_diff", project: string, path: string, side: Side, };

export type Response = { "type": "jobs", jobs: Array<Job>, } | { "type": "decisions", decisions: Array<Ruling>, } | { "type": "helpers", helpers: Array<Helper>, } | { "type": "done" } | { "type": "projects", projects: Array<Project>, } | { "type": "project", project: Project, trusted: boolean, } | { "type": "sessions", sessions: Array<Session>, } | { "type": "session", session: Session, } | { "type": "documents", documents: Array<Document>, } | { "type": "document", disk: DiskText | null, draft: Draft | null, } | { "type": "saved", version: string, } | { "type": "bytes", data: string, } | { "type": "retiring", busy: boolean, } | { "type": "tools", tools: Array<ToolInfo>, } | { "type": "accounts", accounts: Array<Account>, found: Array<Setup>, } | { "type": "usage", usage: Usage, } | { "type": "setup", accounts: Array<AccountSetup>, } | { "type": "setup_file", file: SetupFile, } | { "type": "installs", installs: Array<Install>, runs: Array<Job>, } | { "type": "version", version: string, } | { "type": "git_status", status: GitStatus | null, } | { "type": "git_log", commits: Array<Commit>, } | { "type": "git_changes", changes: Array<FileChange>, } | { "type": "git_diff", patch: string, cut: boolean, } | { "type": "attached", cursor: Cursor, view: View | null, missed: Array<SessionEvent>, };

export type Project = { id: string, path: string, name: string, };

export type Session = { id: string, tool: Tool, account: string | null, title: string, state: SessionState, kind: SessionKind, origin: string | null, 
/**
 * The session whose agent asked for this helper.
 */
parent: string | null, policy: QuotaPolicy, };

export type ApprovalMode = "tool_settings" | "ask_first";

export type SessionState = "starting" | "ready" | "working" | "awaiting_approval" | "awaiting_quota" | "handing_off" | "interrupted" | "failed" | "ended";

export type Cursor = { stream: string, seq: number, };

export type View = { state: SessionState, entries: Array<Entry>, leftovers: Array<Leftover>, fill: Fill | null, };

export type Leftover = { pid: number, command: string, };

export type Entry = { id: string, body: Body, 
/**
 * The job a command step shows.
 */
job?: string, };

export type Body = { "kind": "user", text: string, delivery: Delivery, } | { "kind": "agent", text: string | null, finished: boolean, } | { "kind": "command", command: string, output: string, progress: Progress, exit_code: number | null, } | { "kind": "files", paths: Array<string>, progress: Progress, } | { "kind": "activity", label: string, } | { "kind": "approval", operation: Operation, reason: string | null, decision: Decision | null, } | { "kind": "notice", code: string, detail: string, } | { "kind": "handoff", from: string, to: string, progress: Progress, detail: string, } | { "kind": "helper", session: string, account: string, task: string, progress: Progress, };

export type Delivery = "pending" | "delivered" | "failed" | "unknown";

export type Progress = "waiting" | "running" | "completed" | "failed" | "declined" | "unknown";

export type Operation = { "type": "command", command: string, folder: string | null, } | { "type": "files", paths: Array<string>, } | { "type": "helper", account: string, tool: Tool, task: string, } | { "type": "other", name: string, detail: string, };

export type Decision = "accepted" | "declined" | "expired";

export type SessionEvent = { session: string, seq: number, change: Change, };

export type Change = { "type": "entry", entry: Entry, } | { "type": "text", entry: string, text: string, } | { "type": "state", state: SessionState, } | { "type": "leftovers", leftovers: Array<Leftover>, } | { "type": "filled", fill: Fill, } | { "type": "tool", name: string, status: ToolStatus, detail: string | null, } | { "type": "lost" };

export type ToolStatus = "starting" | "ready" | "failed";
