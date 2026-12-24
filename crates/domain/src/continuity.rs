//! file: crates/domain/src/continuity.rs
//! importable: yes
//!
//! description: How a task goes on when its account is used up, and what the next agent has to know.

use crate::{AccountId, Tool};
use serde::{Deserialize, Serialize};

/// What happens when the limit of an account is reached.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "when", rename_all = "snake_case")]
pub enum QuotaPolicy {
    /// The session stops until the user decides.
    #[default]
    Ask,
    /// The same account goes on after its limit has started over.
    Wait,
    /// Another account takes over. Without a free one the session waits.
    HandOff { order: AccountOrder, other_tools: bool },
}

/// Which account takes over first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AccountOrder {
    /// The one whose longest window starts over first, its rest would be lost soonest.
    SoonestReset,
    /// The order the user gave the accounts.
    Listed,
}

/// An earlier part of a session that another account holds in its history.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Leg {
    pub tool: Tool,
    pub account: Option<AccountId>,
    pub source: String,
}

/// The state of a task as the core knows it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Checkpoint {
    /// Messages of the user in order. The last one is always complete.
    pub messages: Vec<String>,
    /// The end of the last answer.
    pub answer: Option<String>,
    /// Commands with their outcome.
    pub commands: Vec<String>,
    pub files: Vec<String>,
    /// Commands that still ran when the checkpoint was made.
    pub running: Vec<String>,
}

/// A long command that runs under the core and not under an agent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Job {
    pub id: String,
    pub command: String,
    pub state: JobState,
    /// The end of its output.
    pub output: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JobState {
    Running,
    Finished(i32),
    /// It is gone without an exit code, so nobody may assume that it finished.
    Lost,
}
