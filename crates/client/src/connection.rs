//! file: crates/client/src/connection.rs
//! importable: yes
//!
//! connect reaches a running core. start_and_connect also starts one when none answers.
//!
//! description: The client side of the local socket.

use crate::{CONTRACT, Call, ErrorInfo, Frame, Locations, Reply, Request, Response, SessionEvent};
use std::collections::HashMap;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::UnixStream;
use tokio::net::unix::OwnedWriteHalf;
use tokio::sync::mpsc::{Receiver, channel};
use tokio::sync::{Mutex as Gate, oneshot};
use tokio::time::sleep;

const QUEUE: usize = 1024;
const TRIES: u32 = 100;
const PAUSE: Duration = Duration::from_millis(50);

type Waiting = Arc<Mutex<Option<HashMap<u64, oneshot::Sender<Reply>>>>>;

/// An open connection to the core.
pub struct Connection {
    output: Gate<OwnedWriteHalf>,
    waiting: Waiting,
    last: AtomicU64,
}

/// Connects to a running core. The receiver ends when the connection is lost.
pub async fn connect(places: &Locations) -> Result<(Connection, Receiver<SessionEvent>), ErrorInfo> {
    let (input, output) = UnixStream::connect(places.socket()).await.map_err(|e| lost(e.to_string()))?.into_split();
    let waiting: Waiting = Arc::new(Mutex::new(Some(HashMap::new())));
    let (tx, events) = channel(QUEUE);
    let answers = waiting.clone();
    tokio::spawn(async move {
        let mut lines = BufReader::new(input).lines();
        while let Ok(Some(line)) = lines.next_line().await {
            match serde_json::from_str(&line) {
                Ok(Frame::Reply { id, reply }) => {
                    if let Some(waiter) = answers.lock().unwrap().as_mut().and_then(|w| w.remove(&id)) {
                        let _ = waiter.send(reply);
                    }
                }
                Ok(Frame::Event { event }) => {
                    if tx.send(event).await.is_err() {
                        break;
                    }
                }
                // Both sides share one contract version, so this is a defect and the line is lost.
                Err(error) => eprintln!("unreadable frame from the core: {error}"),
            }
        }
        answers.lock().unwrap().take();
    });
    let connection = Connection { output: Gate::new(output), waiting, last: AtomicU64::new(0) };
    connection.request(Request::Hello { contract: CONTRACT }).await?;
    Ok((connection, events))
}

/// Connects to the core and starts the given program first when none is running.
pub async fn start_and_connect(places: &Locations, program: &Path) -> Result<(Connection, Receiver<SessionEvent>), ErrorInfo> {
    match connect(places).await {
        Err(error) if error.code == "core_unavailable" => {}
        done => return done,
    }
    let failed = |detail: String| ErrorInfo { code: "core_not_started".into(), detail, retry: true };
    let mut child = Command::new(program).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().map_err(|e| failed(e.to_string()))?;
    for _ in 0..TRIES {
        sleep(PAUSE).await;
        match connect(places).await {
            Err(error) if error.code == "core_unavailable" => {}
            done => {
                // Collects the core when it ends, otherwise it would stay behind as a zombie.
                std::thread::spawn(move || child.wait());
                return done;
            }
        }
        // Another window may have started its core first, then this one leaves with success.
        if let Ok(Some(status)) = child.try_wait()
            && !status.success()
        {
            return Err(failed(format!("the core ended with {status}")));
        }
    }
    Err(failed("the core did not answer".into()))
}

impl Connection {
    /// Sends one request and waits for its answer.
    pub async fn request(&self, request: Request) -> Result<Response, ErrorInfo> {
        let id = self.last.fetch_add(1, Ordering::Relaxed) + 1;
        let (tx, rx) = oneshot::channel();
        self.waiting.lock().unwrap().as_mut().ok_or_else(|| lost("the connection is closed".into()))?.insert(id, tx);
        let line = serde_json::to_string(&Call { id, request }).map_err(|e| lost(e.to_string()))? + "\n";
        self.output.lock().await.write_all(line.as_bytes()).await.map_err(|e| lost(e.to_string()))?;
        match rx.await {
            Ok(Reply::Ok(response)) => Ok(response),
            Ok(Reply::Error(error)) => Err(error),
            Err(_) => Err(lost("the core closed the connection".into())),
        }
    }
}

fn lost(detail: String) -> ErrorInfo {
    ErrorInfo { code: "core_unavailable".into(), detail, retry: true }
}
