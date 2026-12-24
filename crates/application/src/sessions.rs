//! file: crates/application/src/sessions.rs
//! importable: yes
//!
//! description: Starts, finds and controls the sessions of all open projects.

use crate::contracts::{Access, Adapters, Bridge, Capabilities, CheckpointStore, JobHost, ProcessHost, SessionStore};
use crate::jobs::{self, Keys};
use crate::news::News;
use crate::runner::{self, Handle, Order, Tools};
use crate::timeline::{Attached, Cursor};
use crate::{Accounts, Failure, Workspace, new_id};
use domain::{AccountId, ApprovalMode, Decision, EntryId, Job, JobState, ProjectId, QuotaPolicy, Session, SessionId, SessionKind, SessionState, Tool};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use tokio::sync::oneshot;
use tokio::time::{Duration, Instant, sleep, timeout};

const STOP_LIMIT: Duration = Duration::from_secs(15);
// Tools give up on a call that takes a minute.
const WAIT: Duration = Duration::from_secs(45);
const LOOK: Duration = Duration::from_millis(200);

/// Entry point for everything a client can do with a session.
pub struct Sessions {
    workspace: Arc<Workspace>,
    pub(crate) tools: Arc<Tools>,
    pub(crate) news: News,
    running: Mutex<HashMap<SessionId, Handle>>,
    // Side questions run in this empty folder, so no project file or instruction reaches them.
    aside: String,
}

/// What sessions need from outside.
pub struct Outside {
    pub store: Arc<dyn SessionStore>,
    pub checkpoints: Arc<dyn CheckpointStore>,
    pub adapters: Adapters,
    pub accounts: Arc<Accounts>,
    pub processes: Arc<dyn ProcessHost>,
    pub jobs: Arc<dyn JobHost>,
    /// Without it agents cannot reach the core.
    pub bridge: Option<Bridge>,
    pub news: News,
}

/// What a client wants to start.
pub struct NewSession {
    pub tool: Tool,
    pub account: Option<AccountId>,
    pub approvals: ApprovalMode,
    pub kind: SessionKind,
    pub origin: Option<String>,
    pub first: Option<String>,
}

impl Sessions {
    /// aside is an empty folder for side questions.
    pub fn new(workspace: Arc<Workspace>, outside: Outside, aside: String) -> Self {
        let Outside { store, checkpoints, adapters, accounts, processes, jobs, bridge, news } = outside;
        let tools = Tools { store, checkpoints, adapters, accounts, processes, jobs, keys: Arc::new(Keys::new(bridge)) };
        Sessions { workspace, tools: Arc::new(tools), news, running: Mutex::default(), aside }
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

    /// Lists the open sessions that need the core right now.
    pub fn busy(&self) -> Vec<Session> {
        self.running.lock().unwrap().values().map(|h| h.session.borrow().clone()).filter(Session::is_busy).collect()
    }

    /// Lists the open sessions that work right now. A job alone counts as well, although it can do
    /// without the core.
    pub fn active(&self) -> Vec<Session> {
        let jobs = self.tools.jobs.running();
        self.running.lock().unwrap().values().map(|h| h.session.borrow().clone()).filter(|s| s.is_busy() || jobs.contains(&s.id)).collect()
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
                let _ = timeout(STOP_LIMIT, state.wait_for(|s| !s.is_busy())).await;
            }
            let id = session.id.clone();
            let left = runner::leftovers(self.tools.clone(), session).await;
            self.tools.processes.terminate(&left).await;
            jobs::stop_all(&self.tools.jobs, &id);
            let gone = async {
                while self.tools.jobs.running().contains(&id) {
                    sleep(LOOK).await;
                }
            };
            let _ = timeout(STOP_LIMIT, gone).await;
        }
    }

    /// Creates a session and starts its agent. The project must be trusted.
    pub fn start(&self, project: &ProjectId, new: NewSession) -> Result<Session, Failure> {
        // A helper needs a parent and the approval of the user, which this way does not ask for.
        if new.kind == SessionKind::Helper {
            return Err(Failure::safe("helper_not_allowed", "only an agent can ask for a helper"));
        }
        self.create(project, new, None, String::new())
    }

    // Without a title the session is named after its first message.
    pub(crate) fn create(&self, project: &ProjectId, new: NewSession, parent: Option<SessionId>, title: String) -> Result<Session, Failure> {
        let project = self.workspace.trusted(project)?;
        if let Some(id) = &new.account
            && self.tools.accounts.get(id)?.tool != new.tool
        {
            return Err(Failure::safe("account_unknown", "the account belongs to another tool"));
        }
        let session = Session {
            id: SessionId(new_id()),
            project: project.id,
            tool: new.tool,
            account: new.account,
            source: None,
            title: title.chars().take(runner::TITLE).collect(),
            state: SessionState::Starting,
            approvals: new.approvals,
            kind: new.kind,
            origin: new.origin,
            parent,
            policy: QuotaPolicy::default(),
            past: Vec::new(),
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

    /// Chooses what happens when the account is used up. A waiting session follows at once.
    pub async fn set_policy(&self, id: &SessionId, policy: QuotaPolicy) -> Result<(), Failure> {
        self.order(id, |reply| Order::Policy(policy, reply)).await?
    }

    /// Moves a session to another account once that account has checked the task.
    pub async fn hand_off(&self, id: &SessionId, account: AccountId) -> Result<(), Failure> {
        self.order(id, |reply| Order::HandOff(account, reply)).await?
    }

    pub async fn end(&self, id: &SessionId) -> Result<(), Failure> {
        self.order(id, Order::End).await?
    }

    /// Lets idle agents go and forgets the sessions of projects without work in progress.
    ///
    /// Returns the projects that still work.
    pub fn rest(&self) -> Vec<ProjectId> {
        let mut running = self.running.lock().unwrap();
        let busy: Vec<ProjectId> = running.values().map(|h| h.session.borrow().clone()).filter(Session::is_busy).map(|s| s.project).collect();
        running.retain(|_, h| busy.contains(&h.session.borrow().project));
        for handle in running.values() {
            let _ = handle.orders.try_send(Order::Rest);
        }
        busy
    }

    // --- Jobs ---

    /// Asks the user for a job on behalf of an agent and starts it.
    pub async fn start_job(&self, key: &str, command: String) -> Result<Job, Failure> {
        let session = self.changing(key)?;
        if command.trim().is_empty() {
            return Err(Failure::safe("job_empty", "the job has no command"));
        }
        let id = self.order(&session, |reply| Order::StartJob(command, reply)).await??;
        jobs::look(&self.tools.jobs, &session, &id).await.ok_or_else(no_job)
    }

    pub fn jobs(&self, key: &str) -> Result<Vec<Job>, Failure> {
        let (session, _) = self.tools.keys.check(key)?;
        Ok(self.tools.jobs.list(&session))
    }

    /// Returns when the job has ended, or after a while with a job that still runs.
    pub async fn wait_for_job(&self, key: &str, id: &str) -> Result<Job, Failure> {
        let (session, _) = self.tools.keys.check(key)?;
        let end = Instant::now() + WAIT;
        loop {
            let job = jobs::look(&self.tools.jobs, &session, id).await.ok_or_else(no_job)?;
            if job.state != JobState::Running || Instant::now() >= end {
                return Ok(job);
            }
            sleep(LOOK).await;
        }
    }

    pub fn end_job(&self, key: &str, id: &str) -> Result<(), Failure> {
        self.tools.jobs.stop(&self.changing(key)?, id);
        Ok(())
    }

    /// Stops a job for the user.
    pub fn stop_job(&self, session: &SessionId, id: &str) {
        self.tools.jobs.stop(session, id);
    }

    pub(crate) fn changing(&self, key: &str) -> Result<SessionId, Failure> {
        match self.tools.keys.check(key)? {
            (session, Access::Normal) => Ok(session),
            _ => Err(Failure::safe("job_not_allowed", "during a check jobs can only be read")),
        }
    }

    pub(crate) fn open_session(&self, id: &SessionId) -> Result<Session, Failure> {
        self.running.lock().unwrap().get(id).map(|h| h.session.borrow().clone()).ok_or_else(unknown)
    }

    /// Lists the open helpers of a session.
    pub(crate) fn children(&self, parent: &SessionId) -> Vec<Session> {
        self.running.lock().unwrap().values().map(|h| h.session.borrow().clone()).filter(|s| s.parent.as_ref() == Some(parent)).collect()
    }

    // For news that nobody waits for. A session that is gone needs none.
    pub(crate) async fn post(&self, id: &SessionId, order: Order) {
        let orders = self.running.lock().unwrap().get(id).map(|h| h.orders.clone());
        if let Some(orders) = orders {
            let _ = orders.send(order).await;
        }
    }

    fn folder(&self, session: &Session, project: String) -> String {
        if session.kind == SessionKind::Question { self.aside.clone() } else { project }
    }

    // The lock is released before waiting, a slow session never blocks the others.
    pub(crate) async fn order<T>(&self, id: &SessionId, make: impl FnOnce(oneshot::Sender<T>) -> Order) -> Result<T, Failure> {
        let orders = self.running.lock().unwrap().get(id).map(|h| h.orders.clone()).ok_or_else(unknown)?;
        let (tx, rx) = oneshot::channel();
        orders.send(make(tx)).await.map_err(|_| unknown())?;
        rx.await.map_err(|_| unknown())
    }
}

fn no_job() -> Failure {
    Failure::safe("job_unknown", "the session has no such job")
}

fn unknown() -> Failure {
    Failure::safe("session_unknown", "no such session is open")
}
