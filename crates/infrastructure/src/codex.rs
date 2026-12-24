//! file: crates/infrastructure/src/codex.rs
//! importable: yes
//!
//! Create it with the program and its arguments. The arguments normally hold only app-server.
//!
//! description: Connects Codex to a session through its app server.

// NOTE: The message forms follow Codex 0.177.4. The tool can print them itself with the command
// codex app-server generate-ts. Fields are read one by one, so an added field changes nothing.
//
// XXX: Codex stores the permissions of a conversation with it. A conversation that began with a
// read-only check would stay read-only, so its real permissions are sent with every message.
//
// XXX: Codex keeps a command running after its turn was interrupted. The application finds it
// through the session tag, Codex offers no operation for it.

use crate::processes::tag;
use crate::program::{ASIDE, locate, settle, text, version};
use crate::wire::Wire;
use application::Failure;
use application::contracts::{
    Access, AgentEvent, AgentLink, Capabilities, CapabilityReader, Connection, OpenRequest, PastItem, ProviderAdapter, TaggedProcess, ToolStatus, TurnEnd,
    UsageReader,
};
use async_trait::async_trait;
use domain::Fill;
use domain::{ApprovalMode, Decision, EntryId, Operation, Progress, SessionKind, Tool, Usage, UsageWindow};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use tokio::process::Command;
use tokio::sync::{mpsc, watch};
use tokio::time::{Duration, timeout};

// The first start can load a large configuration.
const START: Duration = Duration::from_secs(60);
const DAY: u32 = 24 * 60 * 60;
const SHORT: Duration = Duration::from_secs(20);

const TESTED: &str = "0.177.4";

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

    async fn start(&self, home: Option<&str>, folder: &str, session: Option<&str>) -> Result<(Arc<Wire>, mpsc::Receiver<Value>), Failure> {
        let mut command = Command::new(&self.program);
        command.args(&self.arguments).current_dir(folder);
        settle(&mut command, "CODEX_HOME", ".codex", home);
        tag(&mut command, Tool::Codex, session);
        let (wire, inbox) = Wire::start(command)?;
        let client = json!({ "name": "desk", "title": "Pakt Desk", "version": env!("CARGO_PKG_VERSION") });
        wire.call("initialize", json!({ "clientInfo": client, "capabilities": null }), START).await?;
        wire.send(json!({ "method": "initialized" })).await?;
        Ok((wire, inbox))
    }
}

#[async_trait]
impl CapabilityReader for Codex {
    async fn capabilities(&self) -> Capabilities {
        Capabilities { version: version(&self.program).await, tested: TESTED, asks_for_files: true, closed_questions: false }
    }
}

#[async_trait]
impl UsageReader for Codex {
    async fn usage(&self, home: &str, folder: &str) -> Result<Usage, Failure> {
        let (wire, _inbox) = self.start(Some(home), folder, None).await?;
        let answer = wire.call("account/rateLimits/read", Value::Null, SHORT).await?;
        Ok(usage(&answer["rateLimits"]))
    }
}

fn usage(limits: &Value) -> Usage {
    let window = |w: &Value| {
        Some(UsageWindow { minutes: w["windowDurationMins"].as_u64()? as u32, used: w["usedPercent"].as_f64()?.round() as u32, resets: w["resetsAt"].as_i64() })
    };
    Usage { plan: text(&limits["planType"]), windows: ["primary", "secondary"].iter().filter_map(|name| window(&limits[*name])).collect() }
}

#[async_trait]
impl ProviderAdapter for Codex {
    async fn open(&self, request: OpenRequest) -> Result<Connection, Failure> {
        let (wire, inbox) = self.start(request.home.as_deref(), &request.folder, Some(&request.session.0)).await?;
        let mut options = json!({ "cwd": request.folder });
        // Without the wish of the user the permissions of the tool stay as they are. A side
        // question may change nothing, whatever the user allows the lead agent.
        let question = request.kind == SessionKind::Question;
        if question || request.approvals == ApprovalMode::AskFirst {
            options["approvalPolicy"] = "untrusted".into();
            options["sandbox"] = if question { "read-only" } else { "workspace-write" }.into();
            options["approvalsReviewer"] = "user".into();
        }
        if request.access == Access::ReadOnly {
            // Nobody is there to answer, the sandbox refuses every change by itself.
            options["approvalPolicy"] = "never".into();
            options["sandbox"] = "read-only".into();
        }
        if question {
            options["developerInstructions"] = ASIDE.into();
        }
        let mut permissions = json!({});
        if request.checked {
            // A conversation that is never saved shows which permissions apply here.
            let mut probe = options.clone();
            probe["ephemeral"] = true.into();
            let real = wire.call("thread/start", probe, START).await?;
            permissions = json!({ "approvalPolicy": real["approvalPolicy"], "approvalsReviewer": real["approvalsReviewer"], "sandboxPolicy": real["sandbox"] });
        }
        if let Some(bridge) = request.bridge {
            // The core asks the user itself, and the user may take a while to answer.
            let variables: serde_json::Map<String, Value> = bridge.variables.into_iter().map(|(name, value)| (name, value.into())).collect();
            let server = json!({
                "command": bridge.program, "args": bridge.arguments, "env": variables,
                "default_tools_approval_mode": "approve", "tool_timeout_sec": DAY,
            });
            options["config"] = json!({ "mcp_servers.desk": server });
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
        let link = Arc::new(Link { wire, thread: thread.clone(), permissions, turn, asked: Mutex::default() });
        let (tx, events) = mpsc::channel(256);
        tokio::spawn(listen(inbox, tx, Arc::downgrade(&link)));
        Ok(Connection { source: thread, link, events })
    }

    async fn history(&self, home: Option<&str>, folder: &str, source: &str) -> Result<Vec<PastItem>, Failure> {
        let unavailable = |f: Failure| Failure::safe("history_unavailable", f.detail);
        let (wire, _inbox) = self.start(home, folder, None).await.map_err(unavailable)?;
        let result = wire.call("thread/read", json!({ "threadId": source, "includeTurns": true }), START).await.map_err(unavailable)?;
        let turns = result["thread"]["turns"].as_array().into_iter().flatten();
        Ok(turns.flat_map(|t| t["items"].as_array().into_iter().flatten()).filter_map(past).collect())
    }

    fn checks_safely(&self) -> bool {
        true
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
    // Sent with every message, empty when the conversation has the right ones.
    permissions: Value,
    turn: watch::Sender<Option<String>>,
    // Requests of the tool that wait for the user, with their ID in its own form.
    asked: Mutex<HashMap<String, Value>>,
}

#[async_trait]
impl AgentLink for Link {
    async fn send(&self, id: &EntryId, message: &str) -> Result<(), Failure> {
        let input = json!([{ "type": "text", "text": message, "text_elements": [] }]);
        let mut params = self.permissions.clone();
        params["threadId"] = self.thread.clone().into();
        params["clientUserMessageId"] = id.0.clone().into();
        params["input"] = input;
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
        // An answer that came after its caller gave up needs no reaction.
        if method.is_empty() {
            continue;
        }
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
        // The last request holds the whole conversation, the total only adds all requests up.
        "thread/tokenUsage/updated" => {
            let usage = &params["tokenUsage"];
            Some(AgentEvent::Filled(Fill { used: usage["last"]["totalTokens"].as_u64()?, size: usage["modelContextWindow"].as_u64()? }))
        }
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

#[cfg(test)]
mod tests {
    use super::*;

    fn process(name: &str, program: &str, command: &str) -> TaggedProcess {
        TaggedProcess {
            pid: 1,
            born: 1,
            name: name.into(),
            program: Some(program.into()),
            command: command.into(),
            job: false,
            tool: None,
            variables: Vec::new(),
        }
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
        let filled = r#"{"method":"thread/tokenUsage/updated","params":{"threadId":"t","turnId":"u","tokenUsage":{"total":{"totalTokens":900},"last":{"totalTokens":300},"modelContextWindow":1000}}}"#;
        assert_eq!(read(filled), Some(AgentEvent::Filled(Fill { used: 300, size: 1000 })));
        assert_eq!(read(r#"{"method":"something/new","params":{}}"#), None);
    }

    // The form comes from the answer of a real account.
    #[test]
    fn the_limits_of_an_account_are_read() {
        let limits = json!({
            "primary": { "usedPercent": 13, "windowDurationMins": 300, "resetsAt": 1797986152 },
            "secondary": { "usedPercent": 50, "windowDurationMins": 10080, "resetsAt": null },
            "planType": "team"
        });
        let windows = vec![UsageWindow { minutes: 300, used: 13, resets: Some(1797986152) }, UsageWindow { minutes: 10080, used: 50, resets: None }];
        assert_eq!(usage(&limits), Usage { plan: Some("team".into()), windows });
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
