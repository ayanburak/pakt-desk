//! file: crates/desktop/src/main.rs
//! importable: no
//!
//! Start it with the path of a folder to open that folder. The core has to lie next to it.
//!
//! description: The desktop window, a thin layer between the interface and the core.

// NOTE: No rule lives here. The window forwards requests to the core and events to the page. It
// opens before the core is reached, the page asks for the connection once it is on screen.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

// XXX: The web engine reads its settings only from the environment at its start. They keep an open
// document below the memory target, docs/technical/teknik.md has the figures. A value that the
// user sets wins. The names belong to WebKitGTK and the graphics libraries, an update can change
// what they do.

use client::{Connection, ErrorInfo, Event, Locations, Request, Response, retire, start_and_connect};
use serde::Serialize;
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::Command;
use std::sync::Arc;
use tauri::State;
use tauri::ipc::Channel;
use tokio::sync::Mutex;

const CORE: &str = "workspace-core";
const BATCH: usize = 256;

// Drawing without the graphics card saves memory and scrolls equally well.
const DRAWING: (&str, &str) = ("WEBKIT_DISABLE_COMPOSITING_MODE", "1");
const DRIVERS: &str = "__EGL_VENDOR_LIBRARY_FILENAMES";
const MESA: &str = "/usr/share/glvnd/egl_vendor.d/50_mesa.json";
const NVIDIA: &str = "0x10de";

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

// Waits until a core of an older version is gone. Its work ends first, or is stopped on request.
#[tauri::command]
async fn renew(stop: bool) -> Result<(), ErrorInfo> {
    retire(&Locations::from_env().map_err(failed)?, stop).await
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

// A laptop with two graphics cards would load the drivers of both. The second one costs more than
// thirty megabytes and stays unused when the screen belongs to the first.
fn needs_only_mesa(cards: &Path) -> bool {
    let read = |card: &Path, name: &str| std::fs::read_to_string(card.join("device").join(name)).unwrap_or_default().trim().to_owned();
    let list: Vec<_> = std::fs::read_dir(cards).into_iter().flatten().flatten().map(|card| card.path()).collect();
    let main = list.iter().find(|card| read(card, "boot_vga") == "1").map(|card| read(card, "vendor"));
    Path::new(MESA).exists() && main.is_some_and(|vendor| vendor != NVIDIA) && list.iter().any(|card| read(card, "vendor") == NVIDIA)
}

// Starts the program once more in the same process with the settings in place. Changing the own
// environment instead is not safe while other threads may read it.
fn tune() {
    let drivers = needs_only_mesa(Path::new("/sys/class/drm")).then_some((DRIVERS, MESA));
    let missing: Vec<_> = [DRAWING].into_iter().chain(drivers).filter(|(name, _)| std::env::var_os(name).is_none()).collect();
    if let (false, Ok(program)) = (missing.is_empty(), std::env::current_exe()) {
        // This returns only when it fails, and the window works without the settings.
        let error = Command::new(program).args(std::env::args_os().skip(1)).envs(missing).exec();
        eprintln!("the web engine starts without its settings: {error}");
    }
}

fn main() {
    tune();
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .manage(Core::default())
        .invoke_handler(tauri::generate_handler![connect, renew, request, start_folder])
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
