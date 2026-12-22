// Generated from crates/client/src/contract.rs. Do not edit by hand.

export type Event = { "about": "session" } & SessionEvent | { "about": "documents", project: string, };

export type SessionKind = "lead" | "question";

export type Document = { path: string, draft: boolean, };

export type DiskText = { text: string, version: string, };

export type Draft = { text: string, base: string | null, };

export type ErrorInfo = { code: string, detail: string, retry: boolean, };

export type Request = { "method": "hello", contract: number, } | { "method": "recent_projects" } | { "method": "open_project", path: string, } | { "method": "trust_project", project: string, } | { "method": "close_project", project: string, } | { "method": "list_sessions", project: string, } | { "method": "start_session", project: string, approvals: ApprovalMode, kind: SessionKind, origin: string | null, first: string | null, } | { "method": "attach", project: string, session: string, after: Cursor | null, } | { "method": "detach", session: string, } | { "method": "send", session: string, text: string, } | { "method": "answer", session: string, entry: string, accept: boolean, } | { "method": "stop", session: string, } | { "method": "terminate", session: string, } | { "method": "retry", session: string, } | { "method": "end", session: string, } | { "method": "list_documents", project: string, } | { "method": "watch_documents", project: string, } | { "method": "open_document", project: string, path: string, } | { "method": "save_document", project: string, path: string, text: string, base: string | null, } | { "method": "save_draft", project: string, path: string, text: string, base: string | null, } | { "method": "drop_draft", project: string, path: string, };

export type Response = { "type": "done" } | { "type": "projects", projects: Array<Project>, } | { "type": "project", project: Project, trusted: boolean, } | { "type": "sessions", sessions: Array<Session>, } | { "type": "session", session: Session, } | { "type": "documents", documents: Array<Document>, } | { "type": "document", disk: DiskText | null, draft: Draft | null, } | { "type": "saved", version: string, } | { "type": "attached", cursor: Cursor, view: View | null, missed: Array<SessionEvent>, };

export type Project = { id: string, path: string, name: string, };

export type Session = { id: string, title: string, state: SessionState, kind: SessionKind, origin: string | null, };

export type ApprovalMode = "tool_settings" | "ask_first";

export type SessionState = "starting" | "ready" | "working" | "awaiting_approval" | "interrupted" | "failed" | "ended";

export type Cursor = { stream: string, seq: number, };

export type View = { state: SessionState, entries: Array<Entry>, leftovers: Array<Leftover>, };

export type Leftover = { pid: number, command: string, };

export type Entry = { id: string, body: Body, };

export type Body = { "kind": "user", text: string, delivery: Delivery, } | { "kind": "agent", text: string | null, finished: boolean, } | { "kind": "command", command: string, output: string, progress: Progress, exit_code: number | null, } | { "kind": "files", paths: Array<string>, progress: Progress, } | { "kind": "activity", label: string, } | { "kind": "approval", operation: Operation, reason: string | null, decision: Decision | null, } | { "kind": "notice", code: string, detail: string, };

export type Delivery = "pending" | "delivered" | "failed" | "unknown";

export type Progress = "waiting" | "running" | "completed" | "failed" | "declined" | "unknown";

export type Operation = { "type": "command", command: string, folder: string | null, } | { "type": "files", paths: Array<string>, };

export type Decision = "accepted" | "declined" | "expired";

export type SessionEvent = { session: string, seq: number, change: Change, };

export type Change = { "type": "entry", entry: Entry, } | { "type": "text", entry: string, text: string, } | { "type": "state", state: SessionState, } | { "type": "leftovers", leftovers: Array<Leftover>, } | { "type": "tool", name: string, status: ToolStatus, detail: string | null, } | { "type": "lost" };

export type ToolStatus = "starting" | "ready" | "failed";
