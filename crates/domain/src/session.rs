//! file: crates/domain/src/session.rs
//! importable: yes
//!
//! description: An agent session and the states it may move between.

use crate::{AccountId, Leg, ProjectId, QuotaPolicy, SessionId};
use serde::{Deserialize, Serialize};
use std::fmt;

/// One conversation with an AI tool.
///
/// source is the identity of the same conversation in the history of the AI tool.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Session {
    pub id: SessionId,
    pub project: ProjectId,
    pub tool: Tool,
    /// Missing when the tool runs with the setup it finds on its own.
    pub account: Option<AccountId>,
    pub source: Option<String>,
    pub title: String,
    pub state: SessionState,
    pub approvals: ApprovalMode,
    pub kind: SessionKind,
    /// Document the session was started from.
    pub origin: Option<String>,
    /// The session whose agent asked for this helper.
    pub parent: Option<SessionId>,
    pub policy: QuotaPolicy,
    /// Parts of the conversation other accounts hold, the oldest first.
    pub past: Vec<Leg>,
}

impl Session {
    /// Tells whether the session goes on without the user. It keeps the core alive.
    pub fn is_busy(&self) -> bool {
        self.state.is_active() || (self.state == SessionState::AwaitingQuota && self.policy != QuotaPolicy::Ask)
    }
}

/// An AI tool the application can control.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Tool {
    Codex,
    Claude,
    Antigravity,
}

/// What a session is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SessionKind {
    Lead,
    /// A side question that shares nothing with the lead conversation.
    Question,
    /// Works on a task another agent gave it.
    Helper,
}

/// How much of its working memory a conversation fills, as the tool reports it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Fill {
    pub used: u64,
    pub size: u64,
}

/// Who decides which operations need an approval.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ApprovalMode {
    /// The AI tool keeps the permissions from its own settings.
    ToolSettings,
    /// The user asked to be consulted before commands.
    AskFirst,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SessionState {
    Starting,
    Ready,
    Working,
    AwaitingApproval,
    AwaitingQuota,
    HandingOff,
    Interrupted,
    Failed,
    Ended,
}

/// A change of state the rules do not allow.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InvalidTransition {
    pub from: SessionState,
    pub to: SessionState,
}

impl fmt::Display for InvalidTransition {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "a session cannot move from {:?} to {:?}", self.from, self.to)
    }
}

impl SessionState {
    /// Returns the new state, or an error when the rules forbid the step.
    pub fn advance(self, to: SessionState) -> Result<SessionState, InvalidTransition> {
        use SessionState::*;
        let allowed = match self {
            Starting => matches!(to, Ready | Failed),
            Ready => matches!(to, Working | Ended),
            Working => matches!(to, Ready | AwaitingApproval | AwaitingQuota | HandingOff | Interrupted | Failed),
            AwaitingApproval => matches!(to, Working | Interrupted | Failed),
            AwaitingQuota => matches!(to, Working | HandingOff | Ended),
            HandingOff => matches!(to, Working | Interrupted),
            Interrupted => matches!(to, Working | Ended),
            Failed => matches!(to, Starting | Ended),
            Ended => false,
        };
        if allowed { Ok(to) } else { Err(InvalidTransition { from: self, to }) }
    }

    /// Tells whether work is in progress that must survive a closed window.
    pub fn is_active(self) -> bool {
        matches!(self, SessionState::Starting | SessionState::Working | SessionState::AwaitingApproval | SessionState::HandingOff)
    }

    /// Gives the state a stored session has after the core that ran it disappeared.
    pub fn after_crash(self) -> SessionState {
        match self {
            SessionState::Starting => SessionState::Failed,
            SessionState::Working | SessionState::AwaitingApproval | SessionState::HandingOff => SessionState::Interrupted,
            other => other,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::SessionState::*;

    #[test]
    fn an_ended_session_stays_ended() {
        for to in [Starting, Ready, Working, AwaitingApproval, AwaitingQuota, HandingOff, Interrupted, Failed] {
            assert!(Ended.advance(to).is_err());
        }
    }

    #[test]
    fn a_failed_session_starts_again_before_it_works() {
        assert!(Failed.advance(Working).is_err());
        assert_eq!(Failed.advance(Starting), Ok(Starting));
    }

    #[test]
    fn an_approval_returns_to_work_or_stops() {
        assert_eq!(AwaitingApproval.advance(Working), Ok(Working));
        assert_eq!(AwaitingApproval.advance(Interrupted), Ok(Interrupted));
        assert!(AwaitingApproval.advance(Ready).is_err());
    }

    #[test]
    fn a_crash_never_leaves_a_session_active() {
        for state in [Starting, Ready, Working, AwaitingApproval, AwaitingQuota, HandingOff, Interrupted, Failed, Ended] {
            assert!(!state.after_crash().is_active());
        }
    }
}
