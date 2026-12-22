//! file: crates/infrastructure/src/wire.rs
//! importable: inside the crate
//!
//! description: Runs a tool that exchanges one JSON message per line and matches answers to requests.

// NOTE: The three tools share the line format but not the messages. An answer to a call goes to its
// caller. Everything else, also the answer to a posted request, goes to the queue in its order.
//
// NOTE: Dropping the wire kills the tool. Messages the tool starts itself go to a bounded queue.
// When nobody reads them the tool has to wait, so its output cannot fill the memory.

use application::Failure;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::process::Stdio;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::{Child, ChildStdin, Command};
use tokio::sync::mpsc::{Receiver, channel};
use tokio::sync::{Mutex as Gate, oneshot};
use tokio::time::{Duration, timeout};

const QUEUE: usize = 256;
const ERROR_LINES: usize = 20;

type Waiting = Arc<Mutex<Option<HashMap<u64, oneshot::Sender<Result<Value, String>>>>>>;

pub(crate) struct Wire {
    input: Gate<ChildStdin>,
    waiting: Waiting,
    last: AtomicU64,
    errors: Arc<Mutex<Vec<String>>>,
    _child: Child,
}

impl Wire {
    /// Starts the command and returns the messages it sends on its own.
    pub fn start(mut command: Command) -> Result<(Arc<Wire>, Receiver<Value>), Failure> {
        command.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).kill_on_drop(true);
        let mut child = command.spawn().map_err(|e| Failure::safe("agent_not_started", e))?;
        let (input, output, trouble) = (child.stdin.take().unwrap(), child.stdout.take().unwrap(), child.stderr.take().unwrap());
        let waiting: Waiting = Arc::new(Mutex::new(Some(HashMap::new())));
        let errors = Arc::new(Mutex::new(Vec::new()));
        let (tx, rx) = channel(QUEUE);
        let answers = waiting.clone();
        tokio::spawn(async move {
            let mut lines = BufReader::new(output).lines();
            while let Ok(Some(line)) = lines.next_line().await {
                let Ok(message) = serde_json::from_str::<Value>(&line) else {
                    tracing::debug!(line, "the tool sent a line that is not JSON");
                    continue;
                };
                let id = message["id"].as_u64().filter(|_| message.get("method").is_none());
                let reply = id.and_then(|id| answers.lock().unwrap().as_mut()?.remove(&id));
                match reply {
                    Some(reply) => drop(reply.send(outcome(&message))),
                    None if tx.send(message).await.is_err() => break,
                    None => {}
                }
            }
            // Every request still open learns that no answer will come.
            answers.lock().unwrap().take();
        });
        let kept = errors.clone();
        tokio::spawn(async move {
            let mut lines = BufReader::new(trouble).lines();
            while let Ok(Some(line)) = lines.next_line().await {
                tracing::debug!(line, "tool");
                let mut kept = kept.lock().unwrap();
                if kept.len() == ERROR_LINES {
                    kept.remove(0);
                }
                kept.push(line);
            }
        });
        Ok((Arc::new(Wire { input: Gate::new(input), waiting, last: AtomicU64::new(0), errors, _child: child }), rx))
    }

    /// Sends a request and waits for its answer.
    ///
    /// The error is marked as safe to retry only when the tool refused the request.
    pub async fn call(&self, method: &str, params: Value, limit: Duration) -> Result<Value, Failure> {
        let id = self.last.fetch_add(1, Ordering::Relaxed) + 1;
        let (tx, rx) = oneshot::channel();
        match self.waiting.lock().unwrap().as_mut() {
            Some(waiting) => drop(waiting.insert(id, tx)),
            None => return Err(Failure::safe("agent_closed", self.trouble())),
        }
        self.send(json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params })).await?;
        match timeout(limit, rx).await {
            Ok(Ok(Ok(result))) => Ok(result),
            Ok(Ok(Err(refusal))) => Err(Failure::safe("agent_refused", refusal)),
            Ok(Err(_)) => Err(Failure::new("agent_closed", self.trouble())),
            Err(_) => Err(Failure::new("agent_silent", format!("no answer to {method}"))),
        }
    }

    /// Sends a request whose answer arrives through the queue. Returns the ID of the request.
    pub async fn post(&self, method: &str, params: Value) -> Result<u64, Failure> {
        let id = self.last.fetch_add(1, Ordering::Relaxed) + 1;
        self.send(json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params })).await?;
        Ok(id)
    }

    pub async fn send(&self, message: Value) -> Result<(), Failure> {
        let line = format!("{message}\n");
        self.input.lock().await.write_all(line.as_bytes()).await.map_err(|e| Failure::new("agent_closed", e))
    }

    /// Returns the last lines the tool wrote about its own problems.
    pub fn trouble(&self) -> String {
        self.errors.lock().unwrap().join("\n")
    }
}

/// Reads the result or the explanation of a refusal from an answer.
pub(crate) fn outcome(message: &Value) -> Result<Value, String> {
    match message.get("error") {
        Some(error) => Err(error["message"].as_str().map_or_else(|| error.to_string(), Into::into)),
        None => Ok(message["result"].clone()),
    }
}
