//! file: crates/infrastructure/src/codex.rs
//! importable: yes
//!
//! Create it with the program and its arguments. The arguments normally hold only app-server.
//!
//! description: Connects Codex to a session through its app server.

// NOTE: The message forms follow Codex 0.177.4. The tool can print them itself with the command
// codex app-server generate-ts. Fields are read one by one, so an added field changes nothing.
//
// XXX: Codex keeps a command running after its turn was interrupted. The application finds it
// through the session tag, Codex offers no operation for it.

use crate::processes::TAG;
use crate::wire::Wire;
use application::Failure;
use application::contracts::{AgentEvent, AgentLink, Connection, OpenRequest, PastItem, ProviderAdapter, TaggedProcess, ToolStatus, TurnEnd};
use async_trait::async_trait;
use domain::{ApprovalMode, Decision, EntryId, Operation, Progress, SessionKind};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use tokio::process::Command;
use tokio::sync::{mpsc, watch};
use tokio::time::{Duration, timeout};

// The first start can load a large configuration.
const START: Duration = Duration::from_secs(60);
const SHORT: Duration = Duration::from_secs(20);

const ASIDE: &str = "This is a separate side question about the material in the message. Answer it from that material and \
your own knowledge. Do not use tools or read files. If more material is needed, say which.";

/// The Codex adapter.
pub struct Codex {
    program: String,
    arguments: Vec<String>,
    // Where the program was found and the folder it is really installed in. Both help to
    // recognize the processes of the tool itself.
    found: Option<PathBuf>,
    home: Option<PathBuf>,
}

impl Codex {
    pub fn new(program: impl Into<String>, arguments: Vec<String>) -> Self {
        let program = program.into();
        let found = locate(&program);
        let home = found.as_ref().and_then(|p| p.canonicalize().ok()).and_then(|p| p.parent().map(Path::to_path_buf));
        Codex { program, arguments, found, home }
    }

    async fn start(&self, folder: &str, session: Option<&str>) -> Result<(Arc<Wire>, mpsc::Receiver<Value>), Failure> {
        let mut command = Command::new(&self.program);
        command.args(&self.arguments).current_dir(folder);
        match session {
            Some(id) => command.env(TAG, id),
            None => command.env_remove(TAG),
        };
        let (wire, inbox) = Wire::start(command)?;
        let client = json!({ "name": "workspace", "title": "Workspace", "version": env!("CARGO_PKG_VERSION") });
        wire.call("initialize", json!({ "clientInfo": client, "capabilities": null }), START).await?;
        wire.send(json!({ "method": "initialized" })).await?;
        Ok((wire, inbox))
    }
}

#[async_trait]
impl ProviderAdapter for Codex {
    async fn open(&self, request: OpenRequest) -> Result<Connection, Failure> {
        let (wire, inbox) = self.start(&request.folder, Some(&request.session.0)).await?;
        let mut options = json!({ "cwd": request.folder });
        // Without the wish of the user the permissions of the tool stay as they are. A side
        // question may change nothing, whatever the user allows the lead agent.
        let question = request.kind == SessionKind::Question;
        if question || request.approvals == ApprovalMode::AskFirst {
            options["approvalPolicy"] = "untrusted".into();
            options["sandbox"] = if question { "read-only" } else { "workspace-write" }.into();
            options["approvalsReviewer"] = "user".into();
        }
        if question {
            options["developerInstructions"] = ASIDE.into();
        }
        let method = match request.source {
            Some(source) => {
                options["threadId"] = source.into();
                "thread/resume"
            }
            None => "thread/start",
        };
        let result = wire.call(method, options, START).await?;
        let thread = text(&result["thread"]["id"]).ok_or_else(|| Failure::new("agent_unexpected", "the answer has no thread"))?;
        let (turn, _) = watch::channel(None);
        let link = Arc::new(Link { wire, thread: thread.clone(), turn, asked: Mutex::default() });
        let (tx, events) = mpsc::channel(256);
        tokio::spawn(listen(inbox, tx, Arc::downgrade(&link)));
        Ok(Connection { source: thread, link, events })
    }

    async fn history(&self, folder: &str, source: &str) -> Result<Vec<PastItem>, Failure> {
        let unavailable = |f: Failure| Failure::safe("history_unavailable", f.detail);
        let (wire, _inbox) = self.start(folder, None).await.map_err(unavailable)?;
        let result = wire.call("thread/read", json!({ "threadId": source, "includeTurns": true }), START).await.map_err(unavailable)?;
        let turns = result["thread"]["turns"].as_array().into_iter().flatten();
        Ok(turns.flat_map(|t| t["items"].as_array().into_iter().flatten()).filter_map(past).collect())
    }

    // Codex starts helpers from its own folder and wraps commands in the bwrap sandbox. Installed
    // through npm it is a script, then only the first words of the command reveal it.
    fn is_helper(&self, process: &TaggedProcess) -> bool {
        let program = process.program.as_deref().map(Path::new);
        let own = self.home.as_ref().zip(program).is_some_and(|(home, program)| program.starts_with(home));
        let script = self.found.as_deref().is_some_and(|found| process.command.split(' ').take(2).any(|word| Path::new(word) == found));
        own || script || process.name.starts_with("codex") || process.name == "bwrap"
    }
}

fn past(item: &Value) -> Option<PastItem> {
    match item["type"].as_str()? {
        "userMessage" => Some(PastItem::User { sent_as: text(&item["clientId"]) }),
        "commandExecution" => Some(PastItem::Command { item: text(&item["id"])?, output: text(&item["aggregatedOutput"])? }),
        "agentMessage" => Some(PastItem::Agent { item: text(&item["id"])?, text: text(&item["text"])? }),
        _ => None,
    }
}

// --- Open conversation ---

struct Link {
    wire: Arc<Wire>,
    thread: String,
    turn: watch::Sender<Option<String>>,
    // Requests of the tool that wait for the user, with their ID in its own form.
    asked: Mutex<HashMap<String, Value>>,
}

#[async_trait]
impl AgentLink for Link {
    async fn send(&self, id: &EntryId, message: &str) -> Result<(), Failure> {
        let input = json!([{ "type": "text", "text": message, "text_elements": [] }]);
        let params = json!({ "threadId": self.thread, "clientUserMessageId": id.0, "input": input });
        self.wire.call("turn/start", params, START).await.map(drop)
    }

    async fn answer(&self, request: &str, decision: Decision) -> Result<(), Failure> {
        let id = self.asked.lock().unwrap().remove(request).ok_or_else(|| Failure::safe("approval_closed", "the request is gone"))?;
        let word = if decision == Decision::Accepted { "accept" } else { "decline" };
        self.wire.send(json!({ "id": id, "result": { "decision": word } })).await
    }

    // A stop can arrive before the tool has named the turn.
    async fn interrupt(&self) -> Result<(), Failure> {
        let mut turn = self.turn.subscribe();
        let turn = match timeout(SHORT, turn.wait_for(Option::is_some)).await {
            Ok(Ok(turn)) => turn.clone(),
            _ => return Err(Failure::safe("agent_silent", "the turn has not started")),
        };
        self.wire.call("turn/interrupt", json!({ "threadId": self.thread, "turnId": turn }), SHORT).await.map(drop)
    }
}

// Ends when the tool closes its output or when the session lets go of the link.
async fn listen(mut inbox: mpsc::Receiver<Value>, out: mpsc::Sender<AgentEvent>, link: std::sync::Weak<Link>) {
    let mut files = HashMap::new();
    while let Some(message) = inbox.recv().await {
        let Some(link) = link.upgrade() else { return };
        let (method, params) = (message["method"].as_str().unwrap_or_default(), &message["params"]);
        // Subagents report through the same connection, their steps belong to a later milestone.
        if params["threadId"].as_str().is_some_and(|t| t != link.thread) {
            continue;
        }
        match method {
            "turn/started" => drop(link.turn.send_replace(text(&params["turn"]["id"]))),
            "turn/completed" => drop(link.turn.send_replace(None)),
            _ => {}
        }
        let event = match message.get("id") {
            Some(id) => match ask(method, params, id, &files) {
                Some(event) => {
                    link.asked.lock().unwrap().insert(id.to_string(), id.clone());
                    Some(event)
                }
                None => {
                    // An unanswered request would block the tool for good.
                    let error = json!({ "code": -32601, "message": "not supported by this client" });
                    let _ = link.wire.send(json!({ "id": id, "error": error })).await;
                    Some(AgentEvent::Notice { code: "request_unsupported", detail: method.into() })
                }
            },
            None => translate(method, params, &mut files),
        };
        drop(link);
        if let Some(event) = event
            && out.send(event).await.is_err()
        {
            return;
        }
    }
    let detail = link.upgrade().map(|l| l.wire.trouble()).unwrap_or_default();
    let _ = out.send(AgentEvent::Closed { detail }).await;
}

// A file request names only its item, the paths arrived with the item before it.
fn ask(method: &str, params: &Value, id: &Value, files: &HashMap<String, Vec<String>>) -> Option<AgentEvent> {
    let operation = match method {
        "item/commandExecution/requestApproval" => Operation::Command { command: text(&params["command"])?, folder: text(&params["cwd"]) },
        "item/fileChange/requestApproval" => Operation::Files { paths: files.get(params["itemId"].as_str()?).cloned().unwrap_or_default() },
        _ => return None,
    };
    Some(AgentEvent::ApprovalAsked { request: id.to_string(), item: text(&params["itemId"]), operation, reason: text(&params["reason"]) })
}

fn translate(method: &str, params: &Value, files: &mut HashMap<String, Vec<String>>) -> Option<AgentEvent> {
    let delta = || Some((text(&params["itemId"])?, text(&params["delta"])?));
    match method {
        "item/agentMessage/delta" => delta().map(|(item, text)| AgentEvent::Text { item, text }),
        "item/commandExecution/outputDelta" => delta().map(|(item, text)| AgentEvent::CommandOutput { item, text }),
        "item/started" => item(&params["item"], false, files),
        "item/completed" => item(&params["item"], true, files),
        "serverRequest/resolved" => Some(AgentEvent::ApprovalClosed { request: params["requestId"].to_string() }),
        "turn/completed" => Some(AgentEvent::TurnEnded(match params["turn"]["status"].as_str() {
            Some("interrupted") => TurnEnd::Interrupted,
            Some("failed") => failed(&params["turn"]["error"]),
            _ => TurnEnd::Completed,
        })),
        // A final error comes again with the end of the turn.
        "error" if params["willRetry"] == true => Some(AgentEvent::Notice { code: "agent_retrying", detail: text(&params["error"]["message"])? }),
        "mcpServer/startupStatus/updated" => Some(AgentEvent::ToolStartup {
            name: text(&params["name"])?,
            status: match params["status"].as_str()? {
                "starting" => ToolStatus::Starting,
                "ready" => ToolStatus::Ready,
                _ => ToolStatus::Failed,
            },
            detail: text(&params["error"]),
        }),
        "warning" | "configWarning" => {
            Some(AgentEvent::Notice { code: "agent_warning", detail: text(&params["message"]).or_else(|| text(&params["summary"]))? })
        }
        _ => {
            tracing::trace!(method, "message without a visible step");
            None
        }
    }
}

// The original error is logged in full, the message of a real exhausted quota is still unknown.
fn failed(error: &Value) -> TurnEnd {
    tracing::warn!(%error, "the turn failed");
    let code = if error["codexErrorInfo"] == "usageLimitExceeded" { "quota_exhausted" } else { "turn_failed" };
    TurnEnd::Failed { code, detail: text(&error["message"]).unwrap_or_default() }
}

fn item(item: &Value, finished: bool, files: &mut HashMap<String, Vec<String>>) -> Option<AgentEvent> {
    let id = text(&item["id"])?;
    let progress = match item["status"].as_str() {
        Some("completed") => Progress::Completed,
        Some("failed") => Progress::Failed,
        Some("declined") => Progress::Declined,
        _ => Progress::Running,
    };
    Some(match item["type"].as_str()? {
        "agentMessage" if finished => AgentEvent::TextFinished { item: id, text: text(&item["text"])? },
        "commandExecution" if finished => AgentEvent::CommandFinished {
            item: id,
            command: text(&item["command"])?,
            output: text(&item["aggregatedOutput"]),
            progress,
            exit_code: item["exitCode"].as_i64(),
        },
        "commandExecution" => AgentEvent::CommandStarted { item: id, command: text(&item["command"])? },
        "fileChange" => {
            let paths: Vec<String> = item["changes"].as_array()?.iter().filter_map(|c| text(&c["path"])).collect();
            files.insert(id.clone(), paths.clone());
            AgentEvent::Files { item: id, paths, progress }
        }
        "agentMessage" | "userMessage" | "reasoning" | "hookPrompt" => return None,
        "mcpToolCall" => AgentEvent::Activity { item: id, label: format!("{}: {}", text(&item["server"])?, text(&item["tool"])?) },
        other => AgentEvent::Activity { item: id, label: other.into() },
    })
}

fn text(value: &Value) -> Option<String> {
    value.as_str().map(Into::into)
}

// Finds a program the way the system does when it starts one.
fn locate(program: &str) -> Option<PathBuf> {
    if program.contains('/') {
        return Some(program.into());
    }
    std::env::split_paths(&std::env::var_os("PATH")?).map(|f| f.join(program)).find(|p| p.is_file())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn process(name: &str, program: &str, command: &str) -> TaggedProcess {
        TaggedProcess { pid: 1, born: 1, name: name.into(), program: Some(program.into()), command: command.into() }
    }

    #[test]
    fn only_commands_of_the_agent_count_as_commands() {
        let codex = Codex { program: "codex".into(), arguments: vec![], found: Some("/usr/bin/codex".into()), home: Some("/opt/codex/bin".into()) };
        assert!(codex.is_helper(&process("codex", "/opt/codex/bin/codex", "codex app-server")));
        assert!(codex.is_helper(&process("node", "/usr/bin/node", "node /usr/bin/codex app-server")));
        assert!(codex.is_helper(&process("codex-linux-san", "/other/codex", "codex-linux-sandbox --command sleep 5")));
        assert!(codex.is_helper(&process("bwrap", "/usr/bin/bwrap", "bwrap sleep 5")));
        assert!(!codex.is_helper(&process("node", "/usr/bin/node", "node server.js")));
        assert!(!codex.is_helper(&process("sleep", "/usr/bin/sleep", "sleep 5")));
    }

    // The forms come from a recorded exchange with the real tool.
    #[test]
    fn recorded_messages_become_events() {
        let mut files = HashMap::new();
        let mut read = |line: &str| {
            let message: Value = serde_json::from_str(line).unwrap();
            translate(message["method"].as_str().unwrap(), &message["params"], &mut files)
        };
        let started = r#"{"method":"item/started","params":{"item":{"type":"commandExecution","id":"exec-1","command":"/bin/bash -lc 'ls'","status":"inProgress"},"threadId":"t","turnId":"u"}}"#;
        assert_eq!(read(started), Some(AgentEvent::CommandStarted { item: "exec-1".into(), command: "/bin/bash -lc 'ls'".into() }));
        let stopped = r#"{"method":"turn/completed","params":{"threadId":"t","turn":{"id":"u","items":[],"status":"interrupted","error":null}}}"#;
        assert_eq!(read(stopped), Some(AgentEvent::TurnEnded(TurnEnd::Interrupted)));
        let tool = r#"{"method":"mcpServer/startupStatus/updated","params":{"threadId":"t","name":"blender","status":"starting","error":null}}"#;
        assert_eq!(read(tool), Some(AgentEvent::ToolStartup { name: "blender".into(), status: ToolStatus::Starting, detail: None }));
        let strange = r#"{"method":"item/completed","params":{"item":{"type":"futureThing","id":"f"},"threadId":"t"}}"#;
        assert_eq!(read(strange), Some(AgentEvent::Activity { item: "f".into(), label: "futureThing".into() }));
        assert_eq!(read(r#"{"method":"something/new","params":{}}"#), None);
    }

    #[test]
    fn a_file_request_shows_the_paths_of_its_item() {
        let mut files = HashMap::new();
        item(&json!({ "type": "fileChange", "id": "f1", "status": "inProgress", "changes": [{ "path": "a.md" }] }), false, &mut files);
        let asked = ask("item/fileChange/requestApproval", &json!({ "itemId": "f1", "reason": null }), &json!(7), &files);
        let operation = Operation::Files { paths: vec!["a.md".into()] };
        assert_eq!(asked, Some(AgentEvent::ApprovalAsked { request: "7".into(), item: Some("f1".into()), operation, reason: None }));
    }
}
