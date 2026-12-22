//! file: crates/application/src/lib.rs
//! importable: yes
//!
//! Workspace opens projects and records trust. Sessions runs the conversations, Documents opens
//! and saves files and Git shows the repository. They reach storage, AI tools, processes and the
//! disk through the contracts module.
//!
//! description: Use cases of the core, independent of the database, the AI tool and the interface.

pub mod contracts;
mod documents;
mod failure;
mod git;
mod runner;
mod sessions;
mod timeline;
mod workspace;

pub use documents::{Document, Documents, Opened};
pub use failure::Failure;
pub use git::Git;
pub use sessions::{NewSession, Sessions};
pub use timeline::{Attached, Change, Cursor, Event, View};
pub use workspace::Workspace;

// Identities are random, so records from two machines can meet without a clash.
fn new_id() -> String {
    uuid::Uuid::new_v4().to_string()
}
