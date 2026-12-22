//! file: crates/application/src/lib.rs
//! importable: yes
//!
//! Workspace opens projects and records trust. Sessions runs the conversations. Both receive
//! their storage, AI tool and process access through the contracts module.
//!
//! description: Use cases of the core, independent of the database, the AI tool and the interface.

pub mod contracts;
mod documents;
mod failure;
mod runner;
mod sessions;
mod timeline;
mod workspace;

pub use documents::{Document, Documents, Opened};
pub use failure::Failure;
pub use sessions::{NewSession, Sessions};
pub use timeline::{Attached, Change, Cursor, Event, View};
pub use workspace::Workspace;

// Identities are random, so records from two machines can meet without a clash.
fn new_id() -> String {
    uuid::Uuid::new_v4().to_string()
}
