//! file: crates/infrastructure/src/antigravity.rs
//! importable: yes
//!
//! description: Connects Antigravity to a session through the Agent Client Protocol.

// NOTE: The message forms follow Antigravity 1.6.2. The protocol answers a prompt when its turn is
// over, so the first step after a prompt counts as the acknowledgement. Settings and commands are
// also reported at any time and prove nothing. Its history carries no
// ID of the sent messages. After a crash a message without acknowledgement stays uncertain.
//
// XXX: The tool changes files inside the project without asking, also in the mode that asks
// before commands. No setting of the protocol changes this, the interface says so.

use crate::processes::tag;
use crate::program::{ASIDE, is_program, locate, text, version};
use crate::wire::{Wire, outcome};
use application::Failure;
use application::contracts::{
    AgentEvent, AgentLink, Capabilities, CapabilityReader, Connection, OpenRequest, PastItem, ProviderAdapter, TaggedProcess, TurnEnd, UsageReader,
};
use async_trait::async_trait;
use domain::{ApprovalMode, Decision, EntryId, Operation, Progress, SessionKind, Tool, Usage};
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, Weak};
use tokio::process::Command;
use tokio::sync::{mpsc, oneshot};
use tokio::time::Duration;

const START: Duration = Duration::from_secs(60);
const TESTED: &str = "1.6.2";
// Commands of the agent carry this variable. Its MCP servers do not.
const CHILD: &str = "ANTIGRAVITY_AGENT";

/// The Antigravity adapter.
pub struct Antigravity {
    program: String,
    found: Option<PathBuf>,
}

impl Antigravity {
    pub fn new(program: impl Into<String>) -> Self {
        let program = program.into();
        Antigravity { found: locate(&program), program }
    }

    async fn start(&self, folder: &str, session: Option<&str>) -> Result<(Arc<Wire>, mpsc::Receiver<Value>), Failure> {
        let mut command = Command::new(&self.program);
        command.arg("acp").current_dir(folder).env_remove(CHILD);
        tag(&mut command, Tool::Antigravity, session);
        let (wire, inbox) = Wire::start(command)?;
        let client = json!({ "name": "desk", "title": "Pakt Desk", "version": env!("CARGO_PKG_VERSION") });
        wire.call("initialize", json!({ "protocolVersion": 1, "clientCapabilities": {}, "clientInfo": client }), START).await?;
        Ok((wire, inbox))
    }
}

#[async_trait]
impl CapabilityReader for Antigravity {
    async fn capabilities(&self) -> Capabilities {
        Capabilities { version: version(&self.program).await, tested: TESTED, asks_for_files: false, closed_questions: false }
    }
}

// The tool has one sign-in for the whole computer. Its limits are only shown by a command that
// starts its server and leaves a conversation behind, which is too much for a glance.
#[async_trait]
impl UsageReader for Antigravity {
    async fn usage(&self, _home: &str, _folder: &str) -> Result<Usage, Failure> {
        Err(Failure::safe("usage_unsupported", "the tool does not report its limits"))
    }
}

#[async_trait]
impl ProviderAdapter for Antigravity {
    async fn open(&self, request: OpenRequest) -> Result<Connection, Failure> {
        let (wire, mut inbox) = self.start(&request.folder, Some(&request.session.0)).await?;
        let mut options = json!({ "cwd": request.folder, "mcpServers": [] });
        let question = request.kind == SessionKind::Question;
        if question {
            options["_meta"] = json!({ "antigravity": { "systemPrompt": { "append": ASIDE } } });
        }
        let source = match request.source {
            Some(source) => {
                options["sessionId"] = source.clone().into();
                call(&wire, &mut inbox, "session/resume", options).await?;
                source
            }
            None => {
                let (result, _) = call(&wire, &mut inbox, "session/new", options).await?;
                text(&result["sessionId"]).ok_or_else(|| Failure::new("agent_unexpected", "the answer has no session"))?
            }
        };
        if question || request.approvals == ApprovalMode::AskFirst {
            call(&wire, &mut inbox, "session/set_mode", json!({ "sessionId": source, "modeId": "default" })).await?;
        }
        let link = Arc::new(Link { wire, session: source.clone(), sent: Mutex::default(), asked: Mutex::default(), declined: Mutex::default() });
        let (tx, events) = mpsc::channel(256);
        tokio::spawn(listen(inbox, tx, Arc::downgrade(&link)));
        Ok(Connection { source, link, events })
    }

    // Loading a session replays its whole conversation before the answer arrives.
    async fn history(&self, _home: Option<&str>, folder: &str, source: &str) -> Result<Vec<PastItem>, Failure> {
        let unavailable = |f: Failure| Failure::safe("history_unavailable", f.detail);
        let (wire, mut inbox) = self.start(folder, None).await.map_err(unavailable)?;
        let options = json!({ "sessionId": source, "cwd": folder, "mcpServers": [] });
        let (_, replayed) = call(&wire, &mut inbox, "session/load", options).await.map_err(unavailable)?;
        Ok(past(&replayed))
    }

    fn checks_safely(&self) -> bool {
        false
    }

    fn is_helper(&self, process: &TaggedProcess) -> bool {
        is_program(self.found.as_deref(), process) || !process.variables.iter().any(|v| v == CHILD)
    }
}

// The queue is emptied while the answer is awaited. A long replay would fill it otherwise and the
// tool could never send its answer.
async fn call(wire: &Wire, inbox: &mut mpsc::Receiver<Value>, method: &str, params: Value) -> Result<(Value, Vec<Value>), Failure> {
    let mut seen = Vec::new();
    let answer = wire.call(method, params, START);
    tokio::pin!(answer);
    let result = loop {
        tokio::select! {
            result = &mut answer => break result?,
            Some(message) = inbox.recv() => seen.push(message),
        }
    };
    while let Ok(message) = inbox.try_recv() {
        seen.push(message);
    }
    Ok((result, seen))
}

fn past(messages: &[Value]) -> Vec<PastItem> {
    let mut found: Vec<PastItem> = Vec::new();
    for update in messages.iter().map(|m| &m["params"]["update"]) {
        match update["sessionUpdate"].as_str() {
            Some("user_message_chunk") => found.push(PastItem::User { sent_as: None }),
            Some("agent_message_chunk") => {
                let (Some(id), Some(part)) = (text(&update["messageId"]), text(&update["content"]["text"])) else { continue };
                match found.last_mut() {
                    Some(PastItem::Agent { item, text }) if *item == id => text.push_str(&part),
                    _ => found.push(PastItem::Agent { item: id, text: part }),
                }
            }
            Some("tool_call") => {
                if let (Some(item), Some(output)) = (text(&update["toolCallId"]), update["rawOutput"]["output"].as_str().map(shown)) {
                    found.push(PastItem::Command { item, output });
                }
            }
            _ => {}
        }
    }
    found
}

// --- Open conversation ---

struct Asked {
    id: Value,
    item: Option<String>,
    allow: Option<Value>,
    refuse: Option<Value>,
}

struct Link {
    wire: Arc<Wire>,
    session: String,
    // The one prompt that waits for its acknowledgement.
    sent: Mutex<Option<oneshot::Sender<Result<(), Failure>>>>,
    asked: Mutex<HashMap<String, Asked>>,
    declined: Mutex<HashSet<String>>,
}

impl Link {
    // Without a matching choice the request is cancelled, which the tool treats as a refusal.
    async fn decide(&self, asked: Asked, accept: bool) -> Result<(), Failure> {
        let choice = if accept { asked.allow } else { asked.refuse };
        let outcome = match choice {
            Some(option) => json!({ "outcome": "selected", "optionId": option }),
            None => json!({ "outcome": "cancelled" }),
        };
        self.wire.send(json!({ "jsonrpc": "2.0", "id": asked.id, "result": { "outcome": outcome } })).await
    }
}

#[async_trait]
impl AgentLink for Link {
    // There is no time limit. The tool may think for long before its first step, and a dead
    // tool closes the connection.
    async fn send(&self, _id: &EntryId, message: &str) -> Result<(), Failure> {
        let (tx, arrived) = oneshot::channel();
        *self.sent.lock().unwrap() = Some(tx);
        self.wire.post("session/prompt", json!({ "sessionId": self.session, "prompt": [{ "type": "text", "text": message }] })).await?;
        arrived.await.unwrap_or_else(|_| Err(Failure::new("agent_closed", self.wire.trouble())))
    }

    async fn answer(&self, request: &str, decision: Decision) -> Result<(), Failure> {
        let asked = self.asked.lock().unwrap().remove(request).ok_or_else(|| Failure::safe("approval_closed", "the request is gone"))?;
        let accept = decision == Decision::Accepted;
        if !accept {
            self.declined.lock().unwrap().extend(asked.item.clone());
        }
        self.decide(asked, accept).await
    }

    // The protocol wants every open request closed before the turn can end.
    async fn interrupt(&self) -> Result<(), Failure> {
        let open: Vec<Asked> = self.asked.lock().unwrap().drain().map(|(_, asked)| asked).collect();
        for asked in open {
            self.decide(Asked { refuse: None, ..asked }, false).await?;
        }
        self.wire.send(json!({ "jsonrpc": "2.0", "method": "session/cancel", "params": { "sessionId": self.session } })).await
    }
}

async fn listen(mut inbox: mpsc::Receiver<Value>, out: mpsc::Sender<AgentEvent>, link: Weak<Link>) {
    let mut steps = HashMap::new();
    while let Some(message) = inbox.recv().await {
        let Some(link) = link.upgrade() else { return };
        let params = &message["params"];
        let other = params["sessionId"].as_str().is_some_and(|s| s != link.session);
        let step = params["update"]["sessionUpdate"].as_str().is_none_or(|kind| kind.starts_with("agent_") || kind.starts_with("tool_"));
        let waiting = if other || !step { None } else { link.sent.lock().unwrap().take() };
        let event = match (message["method"].as_str(), message.get("id")) {
            _ if other => None,
            // Only prompts are answered through the queue.
            (None, _) => match (outcome(&message), waiting) {
                (Err(refusal), Some(waiting)) => {
                    let _ = waiting.send(Err(Failure::safe("agent_refused", refusal)));
                    None
                }
                (result, waiting) => {
                    waiting.map(|w| w.send(Ok(())));
                    Some(AgentEvent::TurnEnded(end(result)))
                }
            },
            (Some("session/request_permission"), Some(id)) => {
                waiting.map(|w| w.send(Ok(())));
                Some(ask(params, id, &link))
            }
            (Some(method), Some(id)) => {
                let error = json!({ "code": -32601, "message": "not supported by this client" });
                let _ = link.wire.send(json!({ "jsonrpc": "2.0", "id": id, "error": error })).await;
                Some(AgentEvent::Notice { code: "request_unsupported", detail: method.into() })
            }
            (Some("session/update"), None) => {
                waiting.map(|w| w.send(Ok(())));
                translate(&params["update"], &mut steps, &link.declined.lock().unwrap())
            }
            (Some(method), None) => {
                tracing::trace!(method, "message without a visible step");
                *link.sent.lock().unwrap() = waiting;
                None
            }
        };
        drop(link);
        if let Some(event) = event
            && out.send(event).await.is_err()
        {
            return;
        }
    }
    let detail = link.upgrade().map(|l| {
        l.sent.lock().unwrap().take();
        l.wire.trouble()
    });
    let _ = out.send(AgentEvent::Closed { detail: detail.unwrap_or_default() }).await;
}

fn ask(params: &Value, id: &Value, link: &Link) -> AgentEvent {
    let options = params["options"].as_array().map(Vec::as_slice).unwrap_or_default();
    let option = |kind: &str| options.iter().find(|o| o["kind"] == kind).map(|o| o["optionId"].clone());
    let (call, request) = (&params["toolCall"], id.to_string());
    let item = text(&call["toolCallId"]);
    let asked = Asked { id: id.clone(), item: item.clone(), allow: option("allow_once"), refuse: option("reject_once") };
    link.asked.lock().unwrap().insert(request.clone(), asked);
    let operation = match step(call) {
        Step::Command(command) => Operation::Command { command, folder: None },
        Step::Files(paths) => Operation::Files { paths },
        Step::Other(detail) => Operation::Other { name: text(&call["name"]).unwrap_or_default(), detail },
    };
    AgentEvent::ApprovalAsked { request, item, operation, reason: text(&call["rawInput"]["toolSummary"]) }
}

fn end(result: Result<Value, String>) -> TurnEnd {
    match result {
        Ok(result) => match result["stopReason"].as_str() {
            Some("cancelled") => TurnEnd::Interrupted,
            Some("end_turn") | None => TurnEnd::Completed,
            Some(reason) => TurnEnd::Failed { code: "turn_failed", detail: reason.into() },
        },
        // Logged in full, the message of a real exhausted quota is still unknown.
        Err(detail) => {
            tracing::warn!(detail, "the turn failed");
            TurnEnd::Failed { code: "turn_failed", detail }
        }
    }
}

#[derive(Clone)]
enum Step {
    Command(String),
    Files(Vec<String>),
    Other(String),
}

fn step(call: &Value) -> Step {
    let title = || text(&call["title"]).or_else(|| text(&call["name"])).unwrap_or_default();
    match call["kind"].as_str() {
        Some("execute") => Step::Command(text(&call["rawInput"]["CommandLine"]).unwrap_or_else(title)),
        Some("edit" | "delete" | "move") => Step::Files(call["locations"].as_array().into_iter().flatten().filter_map(|l| text(&l["path"])).collect()),
        _ => Step::Other(title()),
    }
}

// An update repeats only what changed, so the beginning of a step is remembered.
fn translate(update: &Value, steps: &mut HashMap<String, Step>, declined: &HashSet<String>) -> Option<AgentEvent> {
    let kind = update["sessionUpdate"].as_str()?;
    if kind == "agent_message_chunk" {
        let item = text(&update["messageId"]).unwrap_or_else(|| "message".into());
        return Some(AgentEvent::Text { item, text: text(&update["content"]["text"])? });
    }
    if kind != "tool_call" && kind != "tool_call_update" {
        return None;
    }
    let item = text(&update["toolCallId"])?;
    let new = !steps.contains_key(&item);
    let step = steps.entry(item.clone()).or_insert_with(|| step(update)).clone();
    let output = update["rawOutput"]["output"].as_str();
    let (exit_code, output) = (output.and_then(exit_code), output.map(shown));
    let progress = match update["status"].as_str() {
        Some("completed" | "failed") if declined.contains(&item) => Progress::Declined,
        Some("completed") if exit_code.is_none_or(|code| code == 0) => Progress::Completed,
        Some("completed" | "failed") => Progress::Failed,
        _ if new => Progress::Running,
        _ => return None,
    };
    Some(match step {
        Step::Command(command) if progress == Progress::Running => AgentEvent::CommandStarted { item, command },
        Step::Command(command) => AgentEvent::CommandFinished { item, command, output, progress, exit_code },
        Step::Files(paths) => AgentEvent::Files { item, paths, progress },
        Step::Other(label) => AgentEvent::Activity { item, label },
    })
}

// The tool reports a failed command as completed and names the code only in its text.
fn exit_code(output: &str) -> Option<i64> {
    output.strip_prefix("Command exited with code ")?.split('.').next()?.parse().ok()
}

// The tool puts its own words before the output of a finished command.
fn shown(output: &str) -> String {
    let rest = exit_code(output).and_then(|_| output.split_once("\n\nCommand output:\n"));
    rest.map_or(output, |(_, rest)| rest).replace("\r\n", "\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn update(value: Value) -> Value {
        json!({ "method": "session/update", "params": { "sessionId": "s", "update": value } })
    }

    // The forms come from a recorded exchange with the real tool.
    #[test]
    fn a_command_is_shown_once_and_ends_with_its_code() {
        let mut steps = HashMap::new();
        let mut read = |status: &str, output: Value| {
            let call = json!({ "sessionUpdate": if status == "in_progress" { "tool_call" } else { "tool_call_update" }, "toolCallId": "c", "status": status,
                "kind": "execute", "title": "ls", "rawInput": { "CommandLine": "ls" }, "rawOutput": output });
            translate(&call, &mut steps, &HashSet::new())
        };
        assert_eq!(read("in_progress", Value::Null), Some(AgentEvent::CommandStarted { item: "c".into(), command: "ls".into() }));
        assert_eq!(read("pending", Value::Null), None);
        let output = "Command exited with code 2.\n\nCommand output:\nno\r\n".to_owned();
        let finished =
            AgentEvent::CommandFinished { item: "c".into(), command: "ls".into(), output: Some("no\n".into()), progress: Progress::Failed, exit_code: Some(2) };
        assert_eq!(read("completed", json!({ "output": output })), Some(finished));
    }

    #[test]
    fn a_replayed_conversation_becomes_its_steps() {
        let messages = [
            update(json!({ "sessionUpdate": "user_message_chunk", "content": { "type": "text", "text": "Merhaba" } })),
            update(json!({ "sessionUpdate": "agent_thought_chunk", "messageId": "step-1", "content": { "type": "text", "text": "hidden" } })),
            update(json!({ "sessionUpdate": "agent_message_chunk", "messageId": "step-1", "content": { "type": "text", "text": "Se" } })),
            update(json!({ "sessionUpdate": "agent_message_chunk", "messageId": "step-1", "content": { "type": "text", "text": "lam" } })),
            update(json!({ "sessionUpdate": "tool_call", "toolCallId": "c", "kind": "execute", "rawOutput": { "output": "one" } })),
        ];
        assert_eq!(
            past(&messages),
            [
                PastItem::User { sent_as: None },
                PastItem::Agent { item: "step-1".into(), text: "Selam".into() },
                PastItem::Command { item: "c".into(), output: "one".into() },
            ]
        );
    }

    #[test]
    fn a_turn_ends_the_way_the_tool_says() {
        assert_eq!(end(Ok(json!({ "stopReason": "cancelled" }))), TurnEnd::Interrupted);
        assert_eq!(end(Ok(json!({ "stopReason": "end_turn" }))), TurnEnd::Completed);
        assert_eq!(end(Ok(json!({ "stopReason": "refusal" }))), TurnEnd::Failed { code: "turn_failed", detail: "refusal".into() });
    }
}
