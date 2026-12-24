//! file: crates/infrastructure/src/lib.rs
//! importable: yes
//!
//! description: The database, the AI tools and the process access behind the contracts.

mod accounts;
mod antigravity;
mod claude;
mod codex;
mod files;
mod git;
mod jobs;
mod processes;
mod program;
mod storage;
mod wire;

pub use accounts::LocalAccounts;
pub use antigravity::Antigravity;
pub use claude::Claude;
pub use codex::Codex;
pub use files::LocalFiles;
pub use git::InstalledGit;
pub use jobs::{LocalJobs, supervise};
pub use processes::{LinuxProcesses, TAG};
pub use storage::Storage;
