//! file: crates/infrastructure/src/lib.rs
//! importable: yes
//!
//! description: The database, the AI tools and the process access behind the contracts.

pub mod codex;
mod files;
mod processes;
mod storage;
mod wire;

pub use codex::Codex;
pub use files::LocalFiles;
pub use processes::{LinuxProcesses, TAG};
pub use storage::Storage;
