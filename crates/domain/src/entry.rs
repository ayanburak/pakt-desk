//! file: crates/domain/src/entry.rs
//! importable: yes
//!
//! description: One visible step of a conversation, such as a message, a command or an approval.

use crate::{EntryId, SessionId, Tool};
use serde::{Deserialize, Serialize};

/// One step of a conversation.
///
/// source is the identity the AI tool gave to the same step. It links the entry to the
/// history kept by that tool.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub id: EntryId,
    pub source: Option<String>,
    pub body: Body,
}

/// What an entry contains.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Body {
    User {
        text: String,
        delivery: Delivery,
    },
    /// The text is missing until the history of the AI tool has been read.
    Agent {
        text: Option<String>,
        finished: bool,
    },
    Command {
        command: String,
        output: String,
        progress: Progress,
        exit_code: Option<i64>,
    },
    Files {
        paths: Vec<String>,
        progress: Progress,
    },
    /// A step the application shows without understanding its details.
    Activity {
        label: String,
    },
    Approval(Approval),
    Notice {
        code: String,
        detail: String,
    },
    /// The task moves to another account. detail is what the new agent found.
    Handoff {
        from: String,
        to: String,
        progress: Progress,
        detail: String,
    },
    /// Another agent works on a part of the task in a session of its own.
    Helper {
        session: SessionId,
        account: String,
        task: String,
        progress: Progress,
    },
}

/// Whether the AI tool received a message.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Delivery {
    Pending,
    Delivered,
    Failed,
    /// The core stopped before an answer arrived. Such a message is never sent again on its own.
    Unknown,
}

/// State of a command or a file change.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Progress {
    /// The user has not allowed it yet, so nothing has run.
    Waiting,
    Running,
    Completed,
    Failed,
    Declined,
    /// The end was never reported, so nobody may assume it succeeded.
    Unknown,
}

/// A request that waits for the user.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Approval {
    pub operation: Operation,
    pub reason: Option<String>,
    pub decision: Option<Decision>,
}

/// The exact operation the user is asked about.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Operation {
    Command {
        command: String,
        folder: Option<String>,
    },
    Files {
        paths: Vec<String>,
    },
    /// Another agent is started for a part of the task.
    Helper {
        account: String,
        tool: Tool,
        task: String,
    },
    /// Any other step of the tool, such as opening a web page.
    Other {
        name: String,
        detail: String,
    },
}

/// Outcome of an approval request.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Decision {
    Accepted,
    Declined,
    /// The turn ended before the user answered.
    Expired,
}

impl Body {
    /// Settles whatever was still open when the agent went away.
    ///
    /// Returns true when the body changed.
    pub fn abandon(&mut self) -> bool {
        match self {
            Body::User { delivery: d @ Delivery::Pending, .. } => *d = Delivery::Unknown,
            Body::Agent { finished: f @ false, .. } => *f = true,
            // Nobody allowed it, so it certainly did not run.
            Body::Command { progress: p @ Progress::Waiting, .. } | Body::Files { progress: p @ Progress::Waiting, .. } => *p = Progress::Declined,
            Body::Command { progress: p @ Progress::Running, .. }
            | Body::Files { progress: p @ Progress::Running, .. }
            | Body::Handoff { progress: p @ Progress::Running, .. }
            | Body::Helper { progress: p @ Progress::Running, .. } => *p = Progress::Unknown,
            Body::Approval(Approval { decision: d @ None, .. }) => *d = Some(Decision::Expired),
            _ => return false,
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn abandoning_never_claims_success() {
        let mut sent = Body::User { text: "hi".into(), delivery: Delivery::Pending };
        let mut command = Body::Command { command: "make".into(), output: String::new(), progress: Progress::Running, exit_code: None };
        assert!(sent.abandon() && command.abandon());
        assert_eq!(sent, Body::User { text: "hi".into(), delivery: Delivery::Unknown });
        assert!(matches!(command, Body::Command { progress: Progress::Unknown, .. }));
    }

    #[test]
    fn abandoning_a_waiting_command_declines_it() {
        let mut waiting = Body::Command { command: "make".into(), output: String::new(), progress: Progress::Waiting, exit_code: None };
        assert!(waiting.abandon());
        assert!(matches!(waiting, Body::Command { progress: Progress::Declined, .. }));
    }

    #[test]
    fn abandoning_keeps_settled_steps() {
        let mut done = Body::Approval(Approval { operation: Operation::Files { paths: vec![] }, reason: None, decision: Some(Decision::Accepted) });
        assert!(!done.abandon());
    }
}
