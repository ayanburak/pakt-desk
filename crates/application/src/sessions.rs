//! file: crates/application/src/sessions.rs
//! importable: yes
//!
//! description: Starts, finds and controls the sessions of all open projects.

use crate::contracts::{Adapters, Capabilities, ProcessHost, SessionStore};
use crate::runner::{self, Handle, Order, Tools};
use crate::timeline::{Attached, Cursor};
use crate::{Failure, Workspace, new_id};
use domain::{ApprovalMode, Decision, EntryId, ProjectId, Session, SessionId, SessionKind, SessionState, Tool};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use tokio::sync::oneshot;
use tokio::time::{Duration, timeout};

const STOP_LIMIT: Duration = Duration::from_secs(15);

/// Entry point for everything a client can do with a session.
pub struct Sessions {
    workspace: Arc<Workspace>,
    tools: Arc<Tools>,
    running: Mutex<HashMap<SessionId, Handle>>,
    // Side questions run in this empty folder, so no project file or instruction reaches them.
    aside: String,
}

/// What a client wants to start.
pub struct NewSession {
    pub tool: Tool,
    pub approvals: ApprovalMode,
    pub kind: SessionKind,
    pub origin: Option<String>,
    pub first: Option<String>,
}

impl Sessions {
    pub fn new(workspace: Arc<Workspace>, store: Arc<dyn SessionStore>, adapters: Adapters, processes: Arc<dyn ProcessHost>, aside: String) -> Self {
        Sessions { workspace, tools: Arc::new(Tools { store, adapters, processes }), running: Mutex::default(), aside }
    }

    /// Lists the sessions of an open project, the most recently used first.
    pub fn list(&self, project: &ProjectId) -> Result<Vec<Session>, Failure> {
        self.workspace.get(project)?;
        let running = self.running.lock().unwrap();
        let mut list = self.tools.store.sessions(project)?;
        for session in &mut list {
            match running.get(&session.id) {
                Some(handle) => *session = handle.session.borrow().clone(),
                None => session.state = session.state.after_crash(),
            }
        }
        Ok(list)
    }

    /// Reports what each tool supports. The tools are asked at the same time.
    pub async fn tools(&self) -> Vec<(Tool, Capabilities)> {
        let mut asked = Vec::new();
        for tool in [Tool::Codex, Tool::Claude, Tool::Antigravity] {
            if let Ok(adapter) = self.tools.adapter(tool) {
                asked.push((tool, tokio::spawn(async move { adapter.capabilities().await })));
            }
        }
        let mut found = Vec::new();
        for (tool, answer) in asked {
            if let Ok(capabilities) = answer.await {
                found.push((tool, capabilities));
            }
        }
        found
    }

    /// Lists the sessions of all projects that work right now.
    pub fn active(&self) -> Vec<Session> {
        self.running.lock().unwrap().values().map(|h| h.session.borrow().clone()).filter(|s| s.state.is_active()).collect()
    }

    /// Stops every session and ends the commands their agents leave behind.
    ///
    /// Nobody watches afterwards, so a command that survived its agent would stay unnoticed.
    pub async fn stop_all(&self) {
        let active = self.active();
        for session in &active {
            // A session that ends meanwhile has nothing to stop, which is what was wanted.
            let _ = self.stop(&session.id).await;
        }
        for session in active {
            let state = self.running.lock().unwrap().get(&session.id).map(|h| h.session.clone());
            if let Some(mut state) = state {
                let _ = timeout(STOP_LIMIT, state.wait_for(|s| !s.state.is_active())).await;
            }
            let left = runner::leftovers(self.tools.clone(), session).await;
            self.tools.processes.terminate(&left).await;
        }
    }

    /// Creates a session and starts its agent. The project must be trusted.
    pub fn start(&self, project: &ProjectId, new: NewSession) -> Result<Session, Failure> {
        let project = self.workspace.trusted(project)?;
        let session = Session {
            id: SessionId(new_id()),
            project: project.id,
            tool: new.tool,
            source: None,
            title: String::new(),
            state: SessionState::Starting,
            approvals: new.approvals,
            kind: new.kind,
            origin: new.origin,
        };
        self.tools.store.save_session(&session)?;
        let handle = runner::begin(self.tools.clone(), self.folder(&session, project.path), session, new.first)?;
        let session = handle.session.borrow().clone();
        self.running.lock().unwrap().insert(session.id.clone(), handle);
        Ok(session)
    }

    /// Follows a session from a cursor or from the beginning.
    ///
    /// A stored session is brought back without starting its agent.
    pub async fn attach(&self, project: &ProjectId, id: &SessionId, after: Option<Cursor>) -> Result<Attached, Failure> {
        let project = self.workspace.trusted(project)?;
        {
            let mut running = self.running.lock().unwrap();
            if !running.contains_key(id) {
                let stored = self.tools.store.sessions(&project.id)?.into_iter().find(|s| s.id == *id).ok_or_else(unknown)?;
                running.insert(id.clone(), runner::restore(self.tools.clone(), self.folder(&stored, project.path), stored)?);
            }
        }
        self.order(id, |reply| Order::Attach(after, reply)).await
    }

    pub async fn send(&self, id: &SessionId, text: String) -> Result<(), Failure> {
        if text.trim().is_empty() {
            return Err(Failure::safe("message_empty", "the message has no text"));
        }
        self.order(id, |reply| Order::Send(text, reply)).await?
    }

    pub async fn answer(&self, id: &SessionId, entry: EntryId, decision: Decision) -> Result<(), Failure> {
        self.order(id, |reply| Order::Answer(entry, decision, reply)).await?
    }

    pub async fn stop(&self, id: &SessionId) -> Result<(), Failure> {
        self.order(id, Order::Stop).await?
    }

    /// Ends the commands that kept running after the agent stopped.
    pub async fn terminate(&self, id: &SessionId) -> Result<(), Failure> {
        self.order(id, Order::Terminate).await?
    }

    /// Starts the agent of a failed session again.
    pub async fn retry(&self, id: &SessionId) -> Result<(), Failure> {
        self.order(id, Order::Retry).await?
    }

    pub async fn end(&self, id: &SessionId) -> Result<(), Failure> {
        self.order(id, Order::End).await?
    }

    /// Lets idle agents go and forgets the sessions of projects without work in progress.
    ///
    /// Returns the projects that still work.
    pub fn rest(&self) -> Vec<ProjectId> {
        let mut running = self.running.lock().unwrap();
        let busy: Vec<ProjectId> = running.values().map(|h| h.session.borrow().clone()).filter(|s| s.state.is_active()).map(|s| s.project).collect();
        running.retain(|_, h| busy.contains(&h.session.borrow().project));
        for handle in running.values() {
            let _ = handle.orders.try_send(Order::Rest);
        }
        busy
    }

    fn folder(&self, session: &Session, project: String) -> String {
        if session.kind == SessionKind::Question { self.aside.clone() } else { project }
    }

    // The lock is released before waiting, a slow session never blocks the others.
    async fn order<T>(&self, id: &SessionId, make: impl FnOnce(oneshot::Sender<T>) -> Order) -> Result<T, Failure> {
        let orders = self.running.lock().unwrap().get(id).map(|h| h.orders.clone()).ok_or_else(unknown)?;
        let (tx, rx) = oneshot::channel();
        orders.send(make(tx)).await.map_err(|_| unknown())?;
        rx.await.map_err(|_| unknown())
    }
}

fn unknown() -> Failure {
    Failure::safe("session_unknown", "no such session is open")
}
