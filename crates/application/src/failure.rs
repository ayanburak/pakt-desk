//! file: crates/application/src/failure.rs
//! importable: yes
//!
//! description: The error form shared by every use case.

use std::fmt;

/// An error with a stable code the interface can translate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Failure {
    pub code: &'static str,
    pub detail: String,
    /// True when repeating the same request cannot duplicate work.
    pub retry: bool,
}

impl Failure {
    /// Builds an error that must not be retried blindly.
    pub fn new(code: &'static str, detail: impl fmt::Display) -> Self {
        Failure { code, detail: detail.to_string(), retry: false }
    }

    /// Builds an error for a request that had no effect.
    pub fn safe(code: &'static str, detail: impl fmt::Display) -> Self {
        Failure { retry: true, ..Failure::new(code, detail) }
    }
}

impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code, self.detail)
    }
}

impl std::error::Error for Failure {}
