//! file: crates/domain/src/ruling.rs
//! importable: yes
//!
//! description: A project decision and the states it may move between.

// NOTE: The product calls this a decision. The code already uses that word for the answer to an
// approval request, so the record has a name of its own.

use crate::{ProjectId, RulingId, SessionId};
use serde::{Deserialize, Serialize};

/// A decision an agent proposed. Only the user makes it binding.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ruling {
    pub id: RulingId,
    pub project: ProjectId,
    /// The conversation it comes from.
    pub session: SessionId,
    pub title: String,
    /// The text that goes into the document.
    pub wording: String,
    /// The Markdown document that holds the text.
    pub document: String,
    /// The message of the user, word for word.
    pub response: String,
    /// What the agent had said before that message.
    pub question: Option<String>,
    pub reason: Option<String>,
    pub replaces: Option<RulingId>,
    pub state: RulingState,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RulingState {
    Proposed,
    Active,
    Rejected,
    /// A later decision took its place.
    Superseded,
}

impl Ruling {
    /// Returns the part of the document this decision fills.
    pub fn section(&self) -> String {
        format!("## {}\n\n{}\n", self.title, self.wording)
    }
}

impl RulingState {
    /// Tells whether the rules allow the step.
    pub fn allows(self, to: RulingState) -> bool {
        use RulingState::*;
        matches!((self, to), (Proposed, Active | Rejected) | (Active, Superseded))
    }
}

#[cfg(test)]
mod tests {
    use super::RulingState::*;

    #[test]
    fn a_settled_decision_is_never_proposed_again() {
        for state in [Active, Rejected, Superseded] {
            assert!(!state.allows(Proposed) && !state.allows(Rejected));
        }
        assert!(Active.allows(Superseded) && !Rejected.allows(Active) && !Superseded.allows(Active));
    }
}
