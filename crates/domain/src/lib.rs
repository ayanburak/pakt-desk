//! file: crates/domain/src/lib.rs
//! importable: yes
//!
//! Holds the rules that stay true whatever stores the data or draws it.
//!
//! description: Entities and state transitions of projects and agent sessions.

// NOTE: serde is the only dependency allowed here. The stored form of an entry follows these
// types, so renaming a field or a variant needs a storage migration.

mod account;
mod continuity;
mod entry;
mod ids;
mod ruling;
mod session;

pub use account::{Account, Usage, UsageWindow};
pub use continuity::{AccountOrder, Checkpoint, Job, JobState, Leg, QuotaPolicy};
pub use entry::{Approval, Body, Decision, Delivery, Entry, Operation, Progress};
pub use ids::{AccountId, EntryId, ProjectId, RulingId, SessionId};
pub use ruling::{Ruling, RulingState};
pub use session::{ApprovalMode, Fill, InvalidTransition, Session, SessionKind, SessionState, Tool};

/// A folder the user works in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Project {
    pub id: ProjectId,
    pub path: String,
    pub name: String,
}

/// A command that kept running after its agent stopped.
///
/// The system reuses process IDs, so the start time is part of the identity.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Leftover {
    pub pid: u32,
    pub born: u64,
    pub command: String,
}
