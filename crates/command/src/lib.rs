//! file: crates/command/src/lib.rs
//! importable: yes
//!
//! An AI tool starts it with DESK_KEY in its environment. The key says which session it acts for.
//!
//! description: Offers jobs, helpers and decisions of the core to an agent over MCP.

// NOTE: The bridge keeps no state, so an agent and its bridge can end together without touching a
// job. The core decides what a key may do, nothing is enforced here.

use client::{Connection, ErrorInfo, Locations, Request, Response, connect};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::sync::Arc;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader, stdin, stdout};
use tokio::sync::mpsc::{Sender, channel};
use tokio::task::JoinHandle;

const PROTOCOL: &str = "2025-06-18";

/// Answers requests from the standard input until it closes.
pub async fn bridge() -> std::io::Result<()> {
    let places = Arc::new(Locations::from_env()?);
    let key = std::env::var("DESK_KEY").unwrap_or_default();
    let lead = std::env::var("DESK_ROLE").is_ok_and(|role| role == "lead");
    let (tx, mut answers) = channel::<Value>(16);
    let writer = tokio::spawn(async move {
        let mut output = stdout();
        while let Some(answer) = answers.recv().await {
            if output.write_all(format!("{answer}\n").as_bytes()).await.is_err() || output.flush().await.is_err() {
                break;
            }
        }
    });
    let mut calls: HashMap<String, JoinHandle<()>> = HashMap::new();
    let mut lines = BufReader::new(stdin()).lines();
    while let Some(line) = lines.next_line().await? {
        let Ok(message) = serde_json::from_str::<Value>(&line) else { continue };
        let params = message["params"].clone();
        if message["method"] == "notifications/cancelled" {
            // Closing the connection tells the core that nobody waits for the answer.
            calls.remove(&params["requestId"].to_string()).inspect(JoinHandle::abort);
        }
        let Some(id) = message.get("id").cloned() else { continue };
        let result = match message["method"].as_str().unwrap_or_default() {
            "initialize" => {
                let version = params["protocolVersion"].as_str().unwrap_or(PROTOCOL);
                let server = json!({ "name": "desk", "title": "Pakt Desk", "version": env!("CARGO_PKG_VERSION") });
                json!({ "protocolVersion": version, "capabilities": { "tools": {} }, "serverInfo": server })
            }
            "ping" => json!({}),
            "tools/list" => json!({ "tools": tools(lead) }),
            // A call can wait for the user or for the end of a job, others go on meanwhile.
            "tools/call" => {
                calls.retain(|_, call| !call.is_finished());
                calls.insert(id.to_string(), tokio::spawn(call(places.clone(), key.clone(), id, params, tx.clone())));
                continue;
            }
            _ => {
                let error = json!({ "code": -32601, "message": "unknown method" });
                let _ = tx.send(json!({ "jsonrpc": "2.0", "id": id, "error": error })).await;
                continue;
            }
        };
        let _ = tx.send(json!({ "jsonrpc": "2.0", "id": id, "result": result })).await;
    }
    calls.values().for_each(JoinHandle::abort);
    drop(tx);
    let _ = writer.await;
    Ok(())
}

// Each definition takes room in the memory of the agent, so a helper only gets what it may use.
fn tools(lead: bool) -> Value {
    type Fields<'a> = &'a [(&'a str, bool, &'a str)];
    let tool = |name: &str, about: &str, fields: Fields, reads: bool| {
        let properties: serde_json::Map<String, Value> =
            fields.iter().map(|(name, _, about)| ((*name).into(), json!({ "type": "string", "description": about }))).collect();
        let required: Vec<&str> = fields.iter().filter(|(_, needed, _)| *needed).map(|(name, _, _)| *name).collect();
        let schema = json!({ "type": "object", "properties": properties, "required": required });
        json!({ "name": name, "description": about, "inputSchema": schema, "annotations": { "readOnlyHint": reads } })
    };
    let job: Fields = &[("job", true, "The ID of the job.")];
    let helper: Fields = &[("helper", true, "The ID of the helper.")];
    let mut list = vec![
        tool(
            "start_job",
            "Start a shell command that takes longer than a few minutes, such as a long build, test run or training. It runs in the project folder \
and keeps running when you stop, when the application closes or when another agent takes over the task. The user approves every job first. \
Returns the ID of the job. Use your normal shell for everything short.",
            &[("command", true, "The shell command.")],
            false,
        ),
        tool("list_jobs", "List the jobs of this task with their state and the end of their output.", &[], true),
        tool(
            "wait_for_job",
            "Wait until a job ends, for at most 45 seconds, and return its state. Call it again while the job is running. Nobody wakes you when a \
job ends, so use this instead of sleeping.",
            job,
            true,
        ),
        tool("stop_job", "Stop a running job.", job, false),
        tool("list_decisions", "List the project decisions the user approved. Follow them. intact is false when the document was edited later.", &[], true),
    ];
    if lead {
        list.extend([
            tool(
                "propose_decision",
                "Propose a lasting project decision the user has made in this conversation. It has no effect until the user approves it in the \
application, so go on without waiting. After the approval the application writes the text into the document itself, do not write it there. \
Propose only what the user really decided, never your own assumption.",
                &[
                    ("title", true, "A short heading."),
                    ("wording", true, "The decision as it will stand in the document, in the language of that document."),
                    ("quote", true, "The words of the user that express the decision, copied exactly from one message."),
                    ("document", true, "The Markdown file that will hold it, relative to the project folder."),
                    ("reason", false, "The reason the user gave. Leave it out when the user gave none."),
                    ("replaces", false, "The ID of the active decision this one replaces."),
                ],
                false,
            ),
            tool("list_accounts", "List the names of the accounts and AI tools a helper can use.", &[], true),
            tool(
                "start_helper",
                "Give one self-contained part of your task to another agent. It works in the same folder at the same time and sees nothing of this \
conversation. The user approves every helper first and pays for it from the limits of the account. Returns the ID of the helper.",
                &[
                    ("task", true, "What to do, with everything the helper has to know, the files it may change and the result you expect."),
                    ("account", false, "The name of the account. Without it the helper uses yours."),
                ],
                false,
            ),
            tool("list_helpers", "List the helpers of this task with their state and their last answer.", &[], true),
            tool(
                "wait_for_helper",
                "Wait until a helper stops working, for at most 45 seconds, and return its state and answer. Call it again while the helper works. \
Nobody wakes you when a helper is done.",
                helper,
                true,
            ),
            tool("stop_helper", "Stop a working helper.", helper, false),
        ]);
    }
    Value::Array(list)
}

async fn call(places: Arc<Locations>, key: String, id: Value, params: Value, tx: Sender<Value>) {
    let (text, bad) = match ask(&places, key, &params).await {
        Ok(text) => (text, false),
        Err(error) => (format!("{}: {}", error.code, error.detail), true),
    };
    let result = json!({ "content": [{ "type": "text", "text": text }], "isError": bad });
    let _ = tx.send(json!({ "jsonrpc": "2.0", "id": id, "result": result })).await;
}

async fn ask(places: &Locations, key: String, params: &Value) -> Result<String, ErrorInfo> {
    let field = |name: &str| params["arguments"][name].as_str().unwrap_or_default().to_owned();
    let optional = |name: &str| Some(field(name)).filter(|text| !text.is_empty());
    let request = match params["name"].as_str().unwrap_or_default() {
        "start_job" => Request::StartJob { key, command: field("command") },
        "list_jobs" => Request::ListJobs { key },
        "wait_for_job" => Request::WaitForJob { key, job: field("job") },
        "stop_job" => Request::EndJob { key, job: field("job") },
        "list_decisions" => Request::ReadDecisions { key },
        "propose_decision" => Request::ProposeDecision {
            key,
            title: field("title"),
            wording: field("wording"),
            quote: field("quote"),
            document: field("document"),
            reason: optional("reason"),
            replaces: optional("replaces"),
        },
        "list_accounts" => Request::HelperAccounts { key },
        "start_helper" => Request::StartHelper { key, task: field("task"), account: optional("account") },
        "list_helpers" => Request::ListHelpers { key },
        "wait_for_helper" => Request::WaitForHelper { key, helper: field("helper") },
        "stop_helper" => Request::EndHelper { key, helper: field("helper") },
        other => return Err(ErrorInfo { code: "tool_unknown".into(), detail: other.into(), retry: false }),
    };
    let (connection, _events): (Connection, _) = connect(places).await?;
    match connection.request(request).await? {
        Response::Jobs { jobs } => Ok(serde_json::to_string(&jobs).unwrap_or_default()),
        Response::Helpers { helpers } => Ok(serde_json::to_string(&helpers).unwrap_or_default()),
        // The settings folder and the conversation behind a decision are nothing the agent needs.
        Response::Accounts { accounts, .. } => Ok(json!(accounts.iter().map(|a| json!({ "name": a.name, "tool": a.tool })).collect::<Vec<_>>()).to_string()),
        Response::Decisions { decisions } => {
            let short = |d: &client::Ruling| json!({ "id": d.id, "title": d.title, "wording": d.wording, "document": d.document, "intact": d.intact });
            Ok(json!(decisions.iter().map(short).collect::<Vec<_>>()).to_string())
        }
        _ => Ok("done".into()),
    }
}
