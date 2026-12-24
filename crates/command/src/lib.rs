//! file: crates/command/src/lib.rs
//! importable: yes
//!
//! An AI tool starts it with DESK_KEY in its environment. The key says which session it acts for.
//!
//! description: Offers the long jobs of the core to an agent over MCP.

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
            "tools/list" => json!({ "tools": tools() }),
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

fn tools() -> Value {
    let tool = |name: &str, about: &str, field: Option<(&str, &str)>, reads: bool| {
        let properties = field.map(|(name, about)| json!({ name: { "type": "string", "description": about } })).unwrap_or(json!({}));
        let required: Vec<&str> = field.iter().map(|(name, _)| *name).collect();
        let schema = json!({ "type": "object", "properties": properties, "required": required });
        json!({ "name": name, "description": about, "inputSchema": schema, "annotations": { "readOnlyHint": reads } })
    };
    let job = Some(("job", "The ID of the job."));
    json!([
        tool(
            "start_job",
            "Start a shell command that takes longer than a few minutes, such as a long build, test run or training. It runs in the project folder \
and keeps running when you stop, when the application closes or when another agent takes over the task. The user approves every job first. \
Returns the ID of the job. Use your normal shell for everything short.",
            Some(("command", "The shell command.")),
            false
        ),
        tool("list_jobs", "List the jobs of this task with their state and the end of their output.", None, true),
        tool(
            "wait_for_job",
            "Wait until a job ends, for at most 45 seconds, and return its state. Call it again while the job is running. Nobody wakes you when a \
job ends, so use this instead of sleeping.",
            job,
            true
        ),
        tool("stop_job", "Stop a running job.", job, false),
    ])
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
    let request = match params["name"].as_str().unwrap_or_default() {
        "start_job" => Request::StartJob { key, command: field("command") },
        "list_jobs" => Request::ListJobs { key },
        "wait_for_job" => Request::WaitForJob { key, job: field("job") },
        "stop_job" => Request::EndJob { key, job: field("job") },
        other => return Err(ErrorInfo { code: "tool_unknown".into(), detail: other.into(), retry: false }),
    };
    let (connection, _events): (Connection, _) = connect(places).await?;
    match connection.request(request).await? {
        Response::Jobs { jobs } => Ok(serde_json::to_string(&jobs).unwrap_or_default()),
        _ => Ok("done".into()),
    }
}
