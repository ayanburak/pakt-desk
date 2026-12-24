//! file: crates/application/src/jobs.rs
//! importable: inside the crate
//!
//! description: The keys with which agents reach the core, and the long jobs of their session.

// NOTE: A job runs outside the sandbox of the tool that asked for it. The user therefore approves
// every job in the conversation, whatever the settings of the tool allow.

use crate::contracts::{Access, Bridge, JobHost};
use crate::{Failure, new_id};
use domain::{Entry, Job, JobState, SessionId, SessionKind};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

// Marks the steps of the conversation that show a job.
const MARK: &str = "job:";

pub(crate) fn source(job: &str) -> String {
    format!("{MARK}{job}")
}

/// Returns the ID of the job a step shows.
pub fn job_of(entry: &Entry) -> Option<&str> {
    entry.source.as_deref()?.strip_prefix(MARK)
}

/// Gives every open agent its own key and forgets it together with the agent.
pub(crate) struct Keys {
    pub bridge: Option<Bridge>,
    given: Mutex<HashMap<String, (SessionId, Access)>>,
}

/// A key that ends when this is dropped.
pub(crate) struct Pass {
    keys: Arc<Keys>,
    key: String,
}

impl Keys {
    pub fn new(bridge: Option<Bridge>) -> Self {
        Keys { bridge, given: Mutex::default() }
    }

    pub fn give(self: &Arc<Self>, session: &SessionId, access: Access) -> Pass {
        let key = new_id();
        self.given.lock().unwrap().insert(key.clone(), (session.clone(), access));
        Pass { keys: self.clone(), key }
    }

    pub fn check(&self, key: &str) -> Result<(SessionId, Access), Failure> {
        self.given.lock().unwrap().get(key).cloned().ok_or_else(|| Failure::safe("job_key_unknown", "this agent no longer works on a session"))
    }
}

impl Pass {
    /// Returns the way to the core, or nothing when the bridge is not installed.
    ///
    /// The role only decides which tools the agent is shown. The core checks every call itself.
    pub fn bridge(&self, kind: SessionKind) -> Option<Bridge> {
        let mut bridge = self.keys.bridge.clone()?;
        bridge.variables.push(("DESK_KEY".into(), self.key.clone()));
        bridge.variables.push(("DESK_ROLE".into(), if kind == SessionKind::Lead { "lead" } else { "helper" }.into()));
        Some(bridge)
    }
}

impl Drop for Pass {
    fn drop(&mut self) {
        self.keys.given.lock().unwrap().remove(&self.key);
    }
}

/// Keeps the beginning of a text that is too long for the memory of an agent.
pub(crate) fn shorten(text: &str, limit: usize) -> String {
    match text.char_indices().nth(limit) {
        Some((end, _)) => format!("{}\n[The rest was left out.]", &text[..end]),
        None => text.into(),
    }
}

/// Looks for one job without blocking the shared threads.
pub(crate) async fn look(jobs: &Arc<dyn JobHost>, session: &SessionId, id: &str) -> Option<Job> {
    let (jobs, session, id) = (jobs.clone(), session.clone(), id.to_owned());
    tokio::task::spawn_blocking(move || jobs.list(&session).into_iter().find(|job| job.id == id)).await.ok().flatten()
}

/// Stops the running jobs of a session.
pub(crate) fn stop_all(jobs: &Arc<dyn JobHost>, session: &SessionId) {
    for job in jobs.list(session).iter().filter(|job| job.state == JobState::Running) {
        jobs.stop(session, &job.id);
    }
}
