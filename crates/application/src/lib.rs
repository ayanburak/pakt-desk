//! file: crates/application/src/lib.rs
//! importable: yes
//!
//! Workspace opens projects and records trust. Accounts keeps the sign-ins of the AI tools. Sessions runs the conversations
//! and the helpers of their agents. Decisions keeps what the user approved, Documents opens and saves files and Git shows the repository. Setup shows
//! and changes the configuration of the tools. They reach storage, AI tools, processes and the
//! disk through the contracts module.
//!
//! description: Use cases of the core, independent of the database, the AI tool and the interface.

mod accounts;
pub mod contracts;
mod decisions;
mod documents;
mod failure;
mod git;
mod handoff;
mod helpers;
mod jobs;
mod news;
mod runner;
mod sessions;
mod setup;
mod timeline;
mod workspace;

pub use accounts::Accounts;
pub use decisions::{Decisions, Listed, Proposal, Said, Verdict};
pub use documents::{Document, Documents, Opened};
pub use failure::Failure;
pub use git::Git;
pub use helpers::Helper;
pub use jobs::job_of;
pub use news::{About, News};
pub use sessions::{NewSession, Outside, Sessions};
pub use setup::{Opened as OpenedSetup, Setup, Wanted};
pub use timeline::{Attached, Change, Cursor, Event, View};
pub use workspace::Workspace;

// Identities are random, so records from two machines can meet without a clash.
fn new_id() -> String {
    uuid::Uuid::new_v4().to_string()
}
