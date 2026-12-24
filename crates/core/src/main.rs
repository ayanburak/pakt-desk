//! file: crates/core/src/main.rs
//! importable: no
//!
//! Started with the word job and a folder it only looks after one long command. With the word bridge
//! it offers functions of the core to an agent.
//!
//! A client starts it when no core answers. It leaves on its own once nobody needs it.
//! DESK_CODEX, DESK_CLAUDE and DESK_ANTIGRAVITY replace the program of a tool,
//! which tests use to run a stand-in.
//!
//! description: Connects the subsystems and runs the core process.

mod server;
mod translate;

use application::contracts::{Adapters, Bridge};
use application::{Accounts, Decisions, Documents, Git, News, Outside, Sessions, Setup, Workspace};
use client::Locations;
use domain::Tool;
use infrastructure::{Antigravity, Claude, Codex, InstalledGit, LinuxProcesses, LocalAccounts, LocalFiles, LocalInstalls, LocalJobs, LocalSetup, Storage};
use std::collections::HashMap;
use std::error::Error;
use std::fs::{self, DirBuilder, File, OpenOptions, Permissions, TryLockError};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tracing_subscriber::EnvFilter;

const LOG_LIMIT: u64 = 5 * 1024 * 1024;

fn main() -> Result<(), Box<dyn Error>> {
    let small = || tokio::runtime::Builder::new_current_thread().enable_all().build();
    let words: Vec<_> = std::env::args_os().skip(1).collect();
    match words.first().and_then(|word| word.to_str()) {
        Some("job") => {
            let _ = rustix::process::setsid();
            return Ok(small()?.block_on(infrastructure::supervise(Path::new(words.get(1).ok_or("no folder")?)))?);
        }
        // The standard input is read by a thread that only ends with its next line.
        Some("bridge") => {
            let runtime = small()?;
            runtime.block_on(command::bridge())?;
            runtime.shutdown_background();
            return Ok(());
        }
        _ => {}
    }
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
    let [codex, claude, antigravity] = [("DESK_CODEX", "codex"), ("DESK_CLAUDE", "claude"), ("DESK_ANTIGRAVITY", "agy")].map(|(v, n)| program(v, n));
    let programs = HashMap::from([(Tool::Codex, codex.clone()), (Tool::Claude, claude.clone()), (Tool::Antigravity, antigravity.clone())]);
    let adapters: Adapters = HashMap::from([
        (Tool::Codex, Arc::new(Codex::new(codex, vec!["app-server".into()])) as _),
        (Tool::Claude, Arc::new(Claude::new(claude)) as _),
        (Tool::Antigravity, Arc::new(Antigravity::new(antigravity)) as _),
    ]);
    let workspace = Arc::new(Workspace::new(storage.clone()));
    let aside = places.aside().display().to_string();
    let home: PathBuf = std::env::var_os("HOME").map(Into::into).unwrap_or_default();
    let accounts = Arc::new(Accounts::new(storage.clone(), Arc::new(LocalAccounts { home: home.clone() }), adapters.clone(), aside.clone()));
    // Read once, an update replaces the file while this process runs.
    let own = std::env::current_exe()?;
    let bridge = places.runtime.parent().map(|runtime| Bridge {
        program: own.display().to_string(),
        arguments: vec!["bridge".into()],
        variables: vec![("XDG_RUNTIME_DIR".into(), runtime.display().to_string())],
    });
    let jobs = Arc::new(LocalJobs::new(places.state.join("jobs"), own));
    let news = News::default();
    let (store, checkpoints, processes) = (storage.clone(), storage.clone(), Arc::new(LinuxProcesses));
    let outside = Outside { store, checkpoints, adapters, accounts: accounts.clone(), processes, jobs: jobs.clone(), bridge, news: news.clone() };
    let sessions = Arc::new(Sessions::new(workspace.clone(), outside, aside.clone()));
    let documents = Documents::new(workspace.clone(), Arc::new(LocalFiles), storage.clone());
    let decisions = Decisions::new(workspace.clone(), Arc::new(LocalFiles), storage.clone(), news.clone());
    let git = Git::new(workspace.clone(), Arc::new(InstalledGit));
    let setup = Arc::new(Setup {
        workspace: workspace.clone(),
        accounts: accounts.clone(),
        sessions: sessions.clone(),
        files: Arc::new(LocalSetup { home: home.clone() }),
        edits: storage,
        installs: Arc::new(LocalInstalls { home, programs }),
        jobs,
        folder: aside,
    });
    server::serve(&places.socket(), server::Offer { workspace, sessions, accounts, documents, decisions, git, setup, news }).await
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
    let filter = EnvFilter::try_from_env("DESK_LOG").unwrap_or_else(|_| EnvFilter::new("info"));
    tracing_subscriber::fmt().with_env_filter(filter).with_ansi(false).with_writer(file).init();
    Ok(())
}
