//! file: crates/desktop/src/main.rs
//! importable: no
//!
//! Start it with the path of a folder to open that folder. The core has to lie next to it.
//!
//! description: The desktop window, a thin layer between the interface and the core.

// NOTE: No rule lives here. The window forwards requests to the core and events to the page. It
// opens before the core is reached, the page asks for the connection once it is on screen.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use client::{Connection, ErrorInfo, Event, Locations, Request, Response, start_and_connect};
use serde::Serialize;
use std::sync::Arc;
use tauri::State;
use tauri::ipc::Channel;
use tokio::sync::Mutex;

const CORE: &str = "workspace-core";
const BATCH: usize = 256;

#[derive(Default)]
struct Core(Mutex<Option<Arc<Connection>>>);

/// What the page receives through its channel.
#[derive(Clone, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum Signal {
    Events {
        events: Vec<Event>,
    },
    /// The core is gone, the page has to connect again.
    Disconnected,
}

fn failed(detail: impl ToString) -> ErrorInfo {
    ErrorInfo { code: "core_not_started".into(), detail: detail.to_string(), retry: true }
}

// Reaches the core or starts it. A new connection replaces the old one, which also makes the
// core forget what the page watched before a reload.
#[tauri::command]
async fn connect(signals: Channel<Signal>, core: State<'_, Core>) -> Result<(), ErrorInfo> {
    let mut slot = core.0.lock().await;
    let places = Locations::from_env().map_err(failed)?;
    let program = std::env::current_exe().map_err(failed)?.with_file_name(CORE);
    let (link, mut events) = start_and_connect(&places, &program).await?;
    *slot = Some(Arc::new(link));
    // Everything that arrived meanwhile travels together, a fast answer costs few messages.
    tauri::async_runtime::spawn(async move {
        let mut batch = Vec::new();
        while events.recv_many(&mut batch, BATCH).await > 0 {
            if signals.send(Signal::Events { events: std::mem::take(&mut batch) }).is_err() {
                return;
            }
        }
        let _ = signals.send(Signal::Disconnected);
    });
    Ok(())
}

#[tauri::command]
async fn request(request: Request, core: State<'_, Core>) -> Result<Response, ErrorInfo> {
    let link = core.0.lock().await.clone();
    match link {
        Some(link) => link.request(request).await,
        None => Err(ErrorInfo { code: "core_unavailable".into(), detail: "not connected".into(), retry: true }),
    }
}

// A relative path is resolved here, the core may run in another folder.
#[tauri::command]
fn start_folder() -> Option<String> {
    let path = std::path::absolute(std::env::args_os().nth(1)?).ok()?;
    path.to_str().map(Into::into)
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .manage(Core::default())
        .invoke_handler(tauri::generate_handler![connect, request, start_folder])
        .run(tauri::generate_context!())
        .expect("the window could not start");
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_packager_uses_the_same_identity() {
        let config: serde_json::Value = serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
        assert_eq!(config["identifier"], client::APP_ID);
    }
}
