//! file: crates/core/src/main.rs
//! importable: no
//!
//! A client starts it when no core answers. It leaves on its own once nobody needs it.
//! WORKSPACE_CODEX, WORKSPACE_CLAUDE and WORKSPACE_ANTIGRAVITY replace the program of a tool,
//! which tests use to run a stand-in.
//!
//! description: Connects the subsystems and runs the core process.

mod server;
mod translate;

use application::contracts::Adapters;
use application::{Documents, Git, Sessions, Workspace};
use client::Locations;
use domain::Tool;
use infrastructure::{Antigravity, Claude, Codex, InstalledGit, LinuxProcesses, LocalFiles, Storage};
use std::collections::HashMap;
use std::error::Error;
use std::fs::{self, DirBuilder, File, OpenOptions, Permissions, TryLockError};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt};
use std::path::Path;
use std::sync::Arc;
use tracing_subscriber::EnvFilter;

const LOG_LIMIT: u64 = 5 * 1024 * 1024;

fn main() -> Result<(), Box<dyn Error>> {
    // A terminal that closes sends a signal to its group. The core leaves that group first.
    let _ = rustix::process::setsid();
    let places = Locations::from_env()?;
    for folder in [&places.data, &places.state, &places.runtime, &places.aside()] {
        private(folder)?;
    }
    // The lock is held until the process ends, even when it crashes. A second core gives up.
    let lock = File::create(places.runtime.join("core.lock"))?;
    match lock.try_lock() {
        Err(TryLockError::WouldBlock) => return Ok(()),
        other => other?,
    }
    log(&places.state)?;
    tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build()?.block_on(run(places)).inspect_err(|error| {
        tracing::error!(%error, "the core stopped");
    })
}

// Every subsystem is created and connected here and nowhere else.
async fn run(places: Locations) -> Result<(), Box<dyn Error>> {
    let storage = Arc::new(Storage::open(&places.data)?);
    let program = |variable: &str, name: &str| std::env::var(variable).unwrap_or_else(|_| name.into());
    let adapters: Adapters = HashMap::from([
        (Tool::Codex, Arc::new(Codex::new(program("WORKSPACE_CODEX", "codex"), vec!["app-server".into()])) as _),
        (Tool::Claude, Arc::new(Claude::new(program("WORKSPACE_CLAUDE", "claude"))) as _),
        (Tool::Antigravity, Arc::new(Antigravity::new(program("WORKSPACE_ANTIGRAVITY", "agy"))) as _),
    ]);
    let workspace = Arc::new(Workspace::new(storage.clone()));
    let aside = places.aside().display().to_string();
    let sessions = Arc::new(Sessions::new(workspace.clone(), storage.clone(), adapters, Arc::new(LinuxProcesses), aside));
    let documents = Documents::new(workspace.clone(), Arc::new(LocalFiles), storage);
    let git = Git::new(workspace.clone(), Arc::new(InstalledGit));
    server::serve(&places.socket(), workspace, sessions, documents, git).await
}

// Only the user may look inside, the folders hold conversations and the control socket. The web
// engine may have created one of them first with wider access, so the access is always set.
fn private(folder: &Path) -> std::io::Result<()> {
    if let Some(parent) = folder.parent() {
        fs::create_dir_all(parent)?;
    }
    match DirBuilder::new().mode(0o700).create(folder) {
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => fs::set_permissions(folder, Permissions::from_mode(0o700)),
        other => other,
    }
}

// One earlier log is kept, together they stay below ten megabytes in normal use.
fn log(folder: &Path) -> std::io::Result<()> {
    let path = folder.join("core.log");
    if fs::metadata(&path).is_ok_and(|m| m.len() > LOG_LIMIT) {
        fs::rename(&path, folder.join("core.previous.log"))?;
    }
    let file = OpenOptions::new().create(true).append(true).mode(0o600).open(path)?;
    let filter = EnvFilter::try_from_env("WORKSPACE_LOG").unwrap_or_else(|_| EnvFilter::new("info"));
    tracing_subscriber::fmt().with_env_filter(filter).with_ansi(false).with_writer(file).init();
    Ok(())
}
