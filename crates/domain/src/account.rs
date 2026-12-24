//! file: crates/domain/src/account.rs
//! importable: yes
//!
//! description: A sign-in of an AI tool and the usage its provider reports.

use crate::{AccountId, Tool};

/// One sign-in of an AI tool. home is the settings folder that belongs to it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Account {
    pub id: AccountId,
    pub tool: Tool,
    pub home: String,
    pub name: String,
    /// A removed account stays known, its earlier conversations are still found through it.
    pub linked: bool,
}

/// How much of an account is used up.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Usage {
    pub plan: Option<String>,
    pub windows: Vec<UsageWindow>,
}

impl Usage {
    pub fn is_full(&self) -> bool {
        self.windows.iter().any(|w| w.used >= 100)
    }

    /// Returns when the last full window starts over, or nothing when that is unknown.
    pub fn free_at(&self) -> Option<i64> {
        self.windows.iter().filter(|w| w.used >= 100).filter_map(|w| w.resets).max()
    }
}

/// A limit that starts over after some time.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UsageWindow {
    pub minutes: u32,
    /// In percent.
    pub used: u32,
    /// Seconds since the first day of 1970 in UTC. Missing while the window is untouched.
    pub resets: Option<i64>,
}
