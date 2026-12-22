//! file: crates/infrastructure/src/claude.rs
//! importable: yes
//!
//! description: Connects Claude Code to a session through its streaming JSON interface.

// NOTE: The message forms follow Claude Code 2.1.356. The tool saves a message under the ID it was
// sent with, so its history shows whether a message arrived. A session gets its own ID as the ID
// of the conversation and is known before the first message.
//
// NOTE: The history is a file with one JSON record per line. The structured interface offers no
// way to read it. Only the messages are read, the application never touches the sign-in files.
//
// XXX: The control messages are the ones the official SDK exchanges with the program. The help of
// the command does not describe them, an update can change them without notice.

use crate::processes::TAG;
use crate::program::{ASIDE, is_program, locate, text, version};
use crate::wire::Wire;
use application::Failure;
use application::contracts::{
    AgentEvent, AgentLink, Capabilities, CapabilityReader, Connection, OpenRequest, PastItem, ProviderAdapter, TaggedProcess, ToolStatus, TurnEnd,
};
use async_trait::async_trait;
use domain::{ApprovalMode, Decision, EntryId, Operation, Progress, SessionKind};
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::io::{BufRead, BufReader};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, Weak};
use tokio::process::Command;
use tokio::sync::{mpsc, oneshot};
use tokio::time::{Duration, timeout};

const START: Duration = Duration::from_secs(60);
const TESTED: &str = "2.1.356";
// Commands of the agent carry this variable. Its MCP servers and hooks do not.
const CHILD: &str = "CLAUDE_CODE_CHILD_SESSION";
// A window started from a running Claude session inherits these. The new agent would take itself
// for a part of that session.
const INHERITED: [&str; 6] =
    ["CLAUDECODE", CHILD, "CLAUDE_CODE_SESSION_ID", "CLAUDE_CODE_ENTRYPOINT", "CLAUDE_CODE_MESSAGING_SOCKET", "CLAUDE_CODE_MESSAGING_TOKEN"];
const FILE_TOOLS: [&str; 3] = ["Edit", "Write", "NotebookEdit"];

/// The Claude Code adapter.
pub struct Claude {
    program: String,
    found: Option<PathBuf>,
    // The folder that holds the conversations of the tool.
    projects: Option<PathBuf>,
}

impl Claude {
    pub fn new(program: impl Into<String>) -> Self {
        let program = program.into();
        let own = std::env::var_os("CLAUDE_CONFIG_DIR").map(PathBuf::from);
        let home = own.or_else(|| Some(PathBuf::from(std::env::var_os("HOME")?).join(".claude")));
        Claude { found: locate(&program), program, projects: home.map(|h| h.join("projects")) }
    }

    // The folder is named after the project in a form that long paths shorten, the file is not.
    fn transcript(&self, id: &str) -> Option<PathBuf> {
        let name = format!("{id}.jsonl");
        std::fs::read_dir(self.projects.as_ref()?).ok()?.flatten().map(|f| f.path().join(&name)).find(|p| p.is_file())
    }

    fn command(&self, request: &OpenRequest, id: &str) -> Command {
        let mut command = Command::new(&self.program);
        for name in INHERITED {
            command.env_remove(name);
        }
        command.current_dir(&request.folder).env(TAG, &request.session.0);
        command.args(["-p", "--verbose", "--input-format", "stream-json", "--output-format", "stream-json"]);
        command.args(["--include-partial-messages", "--replay-user-messages", "--permission-prompt-tool", "stdio"]);
        // A conversation without a message was never saved and cannot be resumed.
        command.args([if self.transcript(id).is_some() { "--resume" } else { "--session-id" }, id]);
        if request.kind == SessionKind::Question {
            command.args(["--tools", "", "--strict-mcp-config", "--append-system-prompt", ASIDE]);
            return command;
        }
        // This tool asks through a form the application cannot show yet. Without it the agent asks
        // in its answer.
        command.args(["--disallowedTools", "AskUserQuestion"]);
        if request.approvals == ApprovalMode::AskFirst {
            // A rule that asks wins over every rule of the user that allows.
            let rules = json!({ "permissions": { "ask": ["Bash", "Edit", "Write", "NotebookEdit"] } });
            command.args(["--permission-mode", "manual", "--settings", &rules.to_string()]);
        }
        command
    }
}

#[async_trait]
impl CapabilityReader for Claude {
    async fn capabilities(&self) -> Capabilities {
        Capabilities { version: version(&self.program).await, tested: TESTED, asks_for_files: true, closed_questions: true }
    }
}

#[async_trait]
impl ProviderAdapter for Claude {
    async fn open(&self, request: OpenRequest) -> Result<Connection, Failure> {
        let id = request.source.clone().unwrap_or_else(|| request.session.0.clone());
        let (wire, mut inbox) = Wire::start(self.command(&request, &id))?;
        wire.send(json!({ "type": "control_request", "request_id": "start", "request": { "subtype": "initialize" } })).await?;
        let started = async {
            while let Some(message) = inbox.recv().await {
                if message["type"] == "control_response" && message["response"]["request_id"] == "start" {
                    return match text(&message["response"]["error"]) {
                        Some(error) => Err(Failure::safe("agent_refused", error)),
                        None => Ok(()),
                    };
                }
            }
            Err(Failure::safe("agent_closed", wire.trouble()))
        };
        timeout(START, started).await.map_err(|_| Failure::safe("agent_silent", "no answer to initialize"))??;
        let link = Arc::new(Link { wire, sent: Mutex::default(), asked: Mutex::default(), declined: Mutex::default(), stopping: AtomicBool::new(false) });
        let (tx, events) = mpsc::channel(256);
        tokio::spawn(listen(inbox, tx, Arc::downgrade(&link)));
        Ok(Connection { source: id, link, events })
    }

    async fn history(&self, _folder: &str, source: &str) -> Result<Vec<PastItem>, Failure> {
        let unavailable = |detail: String| Failure::safe("history_unavailable", detail);
        let path = self.transcript(source).ok_or_else(|| unavailable(format!("no conversation {source}")))?;
        let read = move || File::open(path).map(|file| past(BufReader::new(file).lines().map_while(Result::ok)));
        tokio::task::spawn_blocking(read).await.map_err(|e| unavailable(e.to_string()))?.map_err(|e| unavailable(e.to_string()))
    }

    fn is_helper(&self, process: &TaggedProcess) -> bool {
        is_program(self.found.as_deref(), process) || !process.variables.iter().any(|v| v == CHILD)
    }
}

// Texts of one answer are counted, the tool gives them no ID of their own.
fn text_id(message: &str, number: usize) -> String {
    format!("{message}:{number}")
}

fn past(lines: impl Iterator<Item = String>) -> Vec<PastItem> {
    let mut found = Vec::new();
    let mut texts: HashMap<String, usize> = HashMap::new();
    for line in lines {
        let Ok(record) = serde_json::from_str::<Value>(&line) else { continue };
        // Steps of a subagent and texts the tool added itself are no part of the conversation.
        if record["isSidechain"] == true || record["isMeta"] == true {
            continue;
        }
        let message = &record["message"];
        let blocks = message["content"].as_array().map(Vec::as_slice).unwrap_or_default();
        match record["type"].as_str() {
            Some("user") => {
                let results = blocks.iter().filter(|b| b["type"] == "tool_result");
                let outputs: Vec<PastItem> =
                    results.filter_map(|b| Some(PastItem::Command { item: text(&b["tool_use_id"])?, output: plain(&b["content"]) })).collect();
                if outputs.is_empty() {
                    found.extend(text(&record["uuid"]).map(|id| PastItem::User { sent_as: Some(id) }));
                }
                found.extend(outputs);
            }
            Some("assistant") => {
                let Some(id) = text(&message["id"]) else { continue };
                for said in blocks.iter().filter(|b| b["type"] == "text").filter_map(|b| text(&b["text"])) {
                    let count = texts.entry(id.clone()).or_default();
                    found.push(PastItem::Agent { item: text_id(&id, *count), text: said });
                    *count += 1;
                }
            }
            _ => {}
        }
    }
    found
}

// --- Open conversation ---

struct Link {
    wire: Arc<Wire>,
    sent: Mutex<HashMap<String, oneshot::Sender<()>>>,
    // Requests that wait for the user, with the input the tool wants back and its step.
    asked: Mutex<HashMap<String, (Value, Option<String>)>>,
    declined: Mutex<HashSet<String>>,
    stopping: AtomicBool,
}

#[async_trait]
impl AgentLink for Link {
    async fn send(&self, id: &EntryId, message: &str) -> Result<(), Failure> {
        let (tx, arrived) = oneshot::channel();
        self.stopping.store(false, Ordering::SeqCst);
        self.sent.lock().unwrap().insert(id.0.clone(), tx);
        self.wire.send(json!({ "type": "user", "uuid": id.0, "message": { "role": "user", "content": message } })).await?;
        match timeout(START, arrived).await {
            Ok(Ok(())) => Ok(()),
            Ok(Err(_)) => Err(Failure::new("agent_closed", self.wire.trouble())),
            Err(_) => Err(Failure::new("agent_silent", "the message was not acknowledged")),
        }
    }

    async fn answer(&self, request: &str, decision: Decision) -> Result<(), Failure> {
        let (input, item) = self.asked.lock().unwrap().remove(request).ok_or_else(|| Failure::safe("approval_closed", "the request is gone"))?;
        let answer = if decision == Decision::Accepted {
            json!({ "behavior": "allow", "updatedInput": input })
        } else {
            self.declined.lock().unwrap().extend(item);
            json!({ "behavior": "deny", "message": "The user declined this." })
        };
        self.wire.send(json!({ "type": "control_response", "response": { "subtype": "success", "request_id": request, "response": answer } })).await
    }

    async fn interrupt(&self) -> Result<(), Failure> {
        self.stopping.store(true, Ordering::SeqCst);
        self.wire.send(json!({ "type": "control_request", "request_id": "stop", "request": { "subtype": "interrupt" } })).await
    }
}

async fn listen(mut inbox: mpsc::Receiver<Value>, out: mpsc::Sender<AgentEvent>, link: Weak<Link>) {
    let mut reader = Reader::default();
    while let Some(message) = inbox.recv().await {
        let Some(link) = link.upgrade() else { return };
        let seen = message["user_message_uuids"].as_array().into_iter().flatten().chain((message["isReplay"] == true).then_some(&message["uuid"]));
        for id in seen.filter_map(Value::as_str) {
            if let Some(waiting) = link.sent.lock().unwrap().remove(id) {
                let _ = waiting.send(());
            }
        }
        let events = match message["type"].as_str() {
            Some("control_request") => vec![ask(&message, &link).await],
            Some("control_cancel_request") => {
                let request = text(&message["request_id"]).unwrap_or_default();
                link.asked.lock().unwrap().remove(&request);
                vec![AgentEvent::ApprovalClosed { request }]
            }
            Some("result") => {
                // A turn that ended proves that its message arrived.
                for (_, waiting) in link.sent.lock().unwrap().drain() {
                    let _ = waiting.send(());
                }
                let stopped = link.stopping.swap(false, Ordering::SeqCst);
                vec![AgentEvent::TurnEnded(if stopped { TurnEnd::Interrupted } else { reader.end(&message) })]
            }
            _ => reader.read(&message, &link.declined.lock().unwrap()),
        };
        drop(link);
        for event in events {
            if out.send(event).await.is_err() {
                return;
            }
        }
    }
    let detail = link.upgrade().map(|l| {
        l.sent.lock().unwrap().clear();
        l.wire.trouble()
    });
    let _ = out.send(AgentEvent::Closed { detail: detail.unwrap_or_default() }).await;
}

// An unanswered request would block the tool for good, so an unknown one is refused.
async fn ask(message: &Value, link: &Link) -> AgentEvent {
    let (id, request) = (text(&message["request_id"]).unwrap_or_default(), &message["request"]);
    let name = text(&request["tool_name"]).filter(|_| request["subtype"] == "can_use_tool");
    let Some(name) = name else {
        let kind = text(&request["subtype"]).unwrap_or_default();
        let answer = json!({ "subtype": "error", "request_id": id, "error": "not supported by this client" });
        let _ = link.wire.send(json!({ "type": "control_response", "response": answer })).await;
        return AgentEvent::Notice { code: "request_unsupported", detail: kind };
    };
    let (input, item) = (&request["input"], text(&request["tool_use_id"]));
    link.asked.lock().unwrap().insert(id.clone(), (input.clone(), item.clone()));
    let operation = match step(&name, input) {
        Step::Command(command) => Operation::Command { command, folder: None },
        Step::Files(paths) => Operation::Files { paths },
        Step::Other(detail) => Operation::Other { name, detail },
    };
    let reason = text(&request["decision_reason"]).or_else(|| text(&request["description"]));
    AgentEvent::ApprovalAsked { request: id, item, operation, reason }
}

enum Step {
    Command(String),
    Files(Vec<String>),
    Other(String),
}

fn step(name: &str, input: &Value) -> Step {
    if let ("Bash", Some(command)) = (name, text(&input["command"])) {
        return Step::Command(command);
    }
    if FILE_TOOLS.contains(&name) {
        return Step::Files(text(&input["file_path"]).or_else(|| text(&input["notebook_path"])).into_iter().collect());
    }
    let known = ["file_path", "path", "pattern", "url", "query", "description"];
    Step::Other(known.iter().find_map(|key| text(&input[*key])).unwrap_or_default())
}

// What the tool sent so far about the current answer.
#[derive(Default)]
struct Reader {
    message: String,
    texts: usize,
    open: Option<String>,
    commands: HashMap<String, String>,
    files: HashMap<String, Vec<String>>,
    limited: bool,
}

impl Reader {
    fn begin(&mut self, message: &str) {
        if self.message != message {
            (self.message, self.texts, self.open) = (message.into(), 0, None);
        }
    }

    fn next_text(&mut self) -> String {
        self.texts += 1;
        text_id(&self.message, self.texts - 1)
    }

    fn read(&mut self, message: &Value, declined: &HashSet<String>) -> Vec<AgentEvent> {
        // Subagents report through the same connection, their steps belong to a later milestone.
        if message["parent_tool_use_id"].is_string() {
            return Vec::new();
        }
        match message["type"].as_str() {
            Some("stream_event") => self.stream(&message["event"]).into_iter().collect(),
            Some("assistant") => {
                self.begin(message["message"]["id"].as_str().unwrap_or_default());
                message["message"]["content"].as_array().into_iter().flatten().filter_map(|block| self.block(block)).collect()
            }
            Some("user") => {
                let blocks = message["message"]["content"].as_array().into_iter().flatten();
                blocks.filter(|b| b["type"] == "tool_result").filter_map(|b| self.result(b, declined)).collect()
            }
            Some("system") if message["subtype"] == "init" => {
                let servers = message["mcp_servers"].as_array().into_iter().flatten().filter(|s| s["status"] == "failed");
                servers.filter_map(|s| Some(AgentEvent::ToolStartup { name: text(&s["name"])?, status: ToolStatus::Failed, detail: None })).collect()
            }
            Some("rate_limit_event") => {
                self.limited = message["rate_limit_info"]["status"] == "rejected";
                if self.limited {
                    tracing::warn!(info = %message["rate_limit_info"], "the usage limit is reached");
                }
                Vec::new()
            }
            _ => Vec::new(),
        }
    }

    fn stream(&mut self, event: &Value) -> Option<AgentEvent> {
        match event["type"].as_str()? {
            "message_start" => self.begin(event["message"]["id"].as_str()?),
            "content_block_start" if event["content_block"]["type"] == "text" => self.open = Some(self.next_text()),
            "content_block_delta" if event["delta"]["type"] == "text_delta" => {
                return Some(AgentEvent::Text { item: self.open.clone()?, text: text(&event["delta"]["text"])? });
            }
            _ => {}
        }
        None
    }

    fn block(&mut self, block: &Value) -> Option<AgentEvent> {
        match block["type"].as_str()? {
            "text" => {
                let item = self.open.take().unwrap_or_else(|| self.next_text());
                Some(AgentEvent::TextFinished { item, text: text(&block["text"])? })
            }
            "tool_use" => {
                let (item, name) = (text(&block["id"])?, text(&block["name"])?);
                Some(match step(&name, &block["input"]) {
                    Step::Command(command) => {
                        self.commands.insert(item.clone(), command.clone());
                        AgentEvent::CommandStarted { item, command }
                    }
                    Step::Files(paths) => {
                        self.files.insert(item.clone(), paths.clone());
                        AgentEvent::Files { item, paths, progress: Progress::Running }
                    }
                    Step::Other(detail) => AgentEvent::Activity { item, label: format!("{name} {detail}").trim_end().into() },
                })
            }
            _ => None,
        }
    }

    fn result(&mut self, block: &Value, declined: &HashSet<String>) -> Option<AgentEvent> {
        let item = text(&block["tool_use_id"])?;
        let progress = match block["is_error"] == true {
            _ if declined.contains(&item) => Progress::Declined,
            true => Progress::Failed,
            false => Progress::Completed,
        };
        if let Some(paths) = self.files.remove(&item) {
            return Some(AgentEvent::Files { item, paths, progress });
        }
        let command = self.commands.remove(&item)?;
        Some(AgentEvent::CommandFinished { item, command, output: Some(plain(&block["content"])), progress, exit_code: None })
    }

    // The original record is logged in full, the message of a real exhausted quota is still unknown.
    fn end(&self, message: &Value) -> TurnEnd {
        if message["is_error"] != true {
            return TurnEnd::Completed;
        }
        tracing::warn!(subtype = %message["subtype"], result = %message["result"], errors = %message["errors"], "the turn failed");
        let detail = text(&message["result"]).or_else(|| text(&message["errors"][0])).unwrap_or_default();
        TurnEnd::Failed { code: if self.limited { "quota_exhausted" } else { "turn_failed" }, detail }
    }
}

// A result is plain text or a list of parts, of which only the texts can be shown.
fn plain(content: &Value) -> String {
    match content {
        Value::String(text) => text.clone(),
        Value::Array(parts) => parts.iter().filter_map(|p| p["text"].as_str()).collect::<Vec<_>>().join("\n"),
        _ => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(reader: &mut Reader, lines: &[Value]) -> Vec<AgentEvent> {
        lines.iter().flat_map(|l| reader.read(l, &HashSet::from(["no".to_owned()]))).collect()
    }

    // The forms come from a recorded exchange with the real tool.
    #[test]
    fn a_streamed_answer_keeps_one_identity() {
        let events = read(
            &mut Reader::default(),
            &[
                json!({ "type": "stream_event", "event": { "type": "message_start", "message": { "id": "m1" } }, "parent_tool_use_id": null }),
                json!({ "type": "stream_event", "event": { "type": "content_block_start", "index": 0, "content_block": { "type": "thinking" } } }),
                json!({ "type": "assistant", "message": { "id": "m1", "content": [{ "type": "thinking", "thinking": "" }] } }),
                json!({ "type": "stream_event", "event": { "type": "content_block_start", "index": 1, "content_block": { "type": "text", "text": "" } } }),
                json!({ "type": "stream_event", "event": { "type": "content_block_delta", "index": 1, "delta": { "type": "text_delta", "text": "Mer" } } }),
                json!({ "type": "assistant", "message": { "id": "m1", "content": [{ "type": "text", "text": "Merhaba" }] } }),
            ],
        );
        let item = "m1:0".to_owned();
        assert_eq!(events, [AgentEvent::Text { item: item.clone(), text: "Mer".into() }, AgentEvent::TextFinished { item, text: "Merhaba".into() }]);
    }

    #[test]
    fn commands_and_files_end_with_their_outcome() {
        let mut reader = Reader::default();
        let used = |id: &str, name: &str, input: Value| json!({ "type": "tool_use", "id": id, "name": name, "input": input });
        let ended = |id: &str, bad: bool| json!({ "type": "tool_result", "tool_use_id": id, "content": "out", "is_error": bad });
        let events = read(
            &mut reader,
            &[
                json!({ "type": "assistant", "message": { "id": "m", "content": [used("a", "Bash", json!({ "command": "ls" }))] } }),
                json!({ "type": "user", "message": { "content": [ended("a", false)] } }),
                json!({ "type": "assistant", "message": { "id": "m", "content": [used("no", "Write", json!({ "file_path": "/p/a.md" }))] } }),
                json!({ "type": "user", "message": { "content": [ended("no", true)] } }),
                json!({ "type": "assistant", "parent_tool_use_id": "x", "message": { "id": "s", "content": [used("b", "Bash", json!({ "command": "hidden" }))] } }),
                json!({ "type": "assistant", "message": { "id": "m", "content": [used("r", "Read", json!({ "file_path": "/p/b.md" }))] } }),
            ],
        );
        let files = |progress| AgentEvent::Files { item: "no".into(), paths: vec!["/p/a.md".into()], progress };
        let done =
            AgentEvent::CommandFinished { item: "a".into(), command: "ls".into(), output: Some("out".into()), progress: Progress::Completed, exit_code: None };
        assert_eq!(
            events,
            [
                AgentEvent::CommandStarted { item: "a".into(), command: "ls".into() },
                done,
                files(Progress::Running),
                files(Progress::Declined),
                AgentEvent::Activity { item: "r".into(), label: "Read /p/b.md".into() },
            ]
        );
    }

    #[test]
    fn a_rejected_limit_explains_the_failed_turn() {
        let mut reader = Reader::default();
        read(&mut reader, &[json!({ "type": "rate_limit_event", "rate_limit_info": { "status": "rejected" } })]);
        let end = reader.end(&json!({ "type": "result", "subtype": "success", "is_error": true, "result": "limit" }));
        assert_eq!(end, TurnEnd::Failed { code: "quota_exhausted", detail: "limit".into() });
    }

    #[test]
    fn the_history_names_texts_like_the_stream() {
        let lines = [
            json!({ "type": "user", "uuid": "u1", "message": { "content": "Merhaba" } }),
            json!({ "type": "user", "uuid": "u2", "isMeta": true, "message": { "content": "added by the tool" } }),
            json!({ "type": "assistant", "message": { "id": "m1", "content": [{ "type": "thinking", "thinking": "" }] } }),
            json!({ "type": "assistant", "message": { "id": "m1", "content": [{ "type": "text", "text": "Bir" }] } }),
            json!({ "type": "assistant", "message": { "id": "m1", "content": [{ "type": "text", "text": "İki" }] } }),
            json!({ "type": "user", "uuid": "u3", "message": { "content": [{ "type": "tool_result", "tool_use_id": "t", "content": [{ "type": "text", "text": "out" }] }] } }),
            json!({ "type": "assistant", "isSidechain": true, "message": { "id": "s", "content": [{ "type": "text", "text": "subagent" }] } }),
        ];
        let agent = |item: &str, text: &str| PastItem::Agent { item: item.into(), text: text.into() };
        assert_eq!(
            past(lines.iter().map(Value::to_string)),
            [
                PastItem::User { sent_as: Some("u1".into()) },
                agent("m1:0", "Bir"),
                agent("m1:1", "İki"),
                PastItem::Command { item: "t".into(), output: "out".into() }
            ]
        );
    }

    #[test]
    fn servers_of_the_tool_are_no_commands() {
        let claude = Claude { program: "claude".into(), found: None, projects: None };
        let process = |variables: &[&str]| TaggedProcess {
            pid: 1,
            born: 1,
            name: "node".into(),
            program: None,
            command: "node server.js".into(),
            variables: variables.iter().map(|v| (*v).into()).collect(),
        };
        assert!(claude.is_helper(&process(&["PATH", "CLAUDECODE"])));
        assert!(!claude.is_helper(&process(&["PATH", CHILD])));
    }
}
