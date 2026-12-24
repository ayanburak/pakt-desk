//! file: crates/application/src/runner.rs
//! importable: inside the crate
//!
//! description: Runs one session from its first message to its end.

// NOTE: Each session is one task that handles its orders and the events of its agent one after
// another, so the state never needs a lock. Slow work such as starting the agent runs beside it
// and comes back as an order. A closed window is therefore never waited for and never waits.
//
// NOTE: Storage calls block for a short time. They write a few small rows to a local file, which
// takes less than handing the work to another thread.

use crate::contracts::{
    Access, Adapters, AgentEvent, AgentLink, CheckpointStore, Connection, JobHost, OpenRequest, PastItem, ProcessHost, ProviderAdapter, SessionStore, TurnEnd,
};
use crate::handoff::{self, Handed, TAKE_OVER, Target, Transfer};
use crate::jobs::{self, Keys, Pass, job_of};
use crate::timeline::{Attached, Change, Cursor, Timeline, View};
use crate::{Accounts, Failure, new_id};
use domain::{
    AccountId, Approval, Body, Checkpoint, Decision, Delivery, Entry, EntryId, Job, JobState, Leftover, Leg, Operation, Progress, QuotaPolicy, Session,
    SessionId, SessionKind, SessionState, Tool,
};
use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, SystemTime};
use tokio::sync::mpsc::{Receiver, Sender, WeakSender, channel};
use tokio::sync::{oneshot, watch};
use tokio::task::AbortHandle;
use tokio::time::{Instant, sleep, sleep_until};

// A tool that ignores a stop request for this long is ended by force.
const STOP_LIMIT: Duration = Duration::from_secs(10);
// Commands get a moment to end on their own before they count as left over.
const SETTLE: Duration = Duration::from_millis(1500);
const LOOK: Duration = Duration::from_secs(1);
pub(crate) const TITLE: usize = 60;
// A sleeping computer stops the timer, so the clock on the wall is read again after each step.
const NAP: Duration = Duration::from_secs(60);
// Used when the tool does not know when its limit starts over, or contradicts the failed turn.
const BLIND: i64 = 15 * 60;

type Reply<T> = oneshot::Sender<T>;
type Outcome = Result<(), Failure>;

/// What a session needs from outside.
pub(crate) struct Tools {
    pub store: Arc<dyn SessionStore>,
    pub checkpoints: Arc<dyn CheckpointStore>,
    pub adapters: Adapters,
    pub accounts: Arc<Accounts>,
    pub processes: Arc<dyn ProcessHost>,
    pub jobs: Arc<dyn JobHost>,
    pub keys: Arc<Keys>,
}

impl Tools {
    pub fn adapter(&self, tool: Tool) -> Result<Arc<dyn ProviderAdapter>, Failure> {
        self.adapters.get(&tool).cloned().ok_or_else(|| Failure::safe("agent_not_started", "this tool is not supported"))
    }

    // Read again each time, the user may have changed the account meanwhile.
    fn home(&self, account: Option<&AccountId>) -> Result<Option<String>, Failure> {
        account.map(|id| self.accounts.get(id).map(|a| a.home)).transpose()
    }
}

pub(crate) enum Order {
    Attach(Option<Cursor>, Reply<Attached>),
    Send(String, Reply<Outcome>),
    Answer(EntryId, Decision, Reply<Outcome>),
    Stop(Reply<Outcome>),
    Terminate(Reply<Outcome>),
    Retry(Reply<Outcome>),
    End(Reply<Outcome>),
    Policy(QuotaPolicy, Reply<Outcome>),
    HandOff(AccountId, Reply<Outcome>),
    /// An agent wants help. The answer comes once the user has decided.
    AskHelper {
        account: String,
        tool: Tool,
        task: String,
        reply: Reply<Outcome>,
    },
    /// What became of a helper of this session.
    Helper {
        session: SessionId,
        account: String,
        task: String,
        progress: Progress,
    },
    Report(Reply<Report>),
    /// Looks for a message of the user and what the agent had said before it.
    Said(String, Reply<Option<(String, Option<String>)>>),
    /// An agent wants to start a job. The answer is the ID of the job.
    StartJob(String, Reply<Result<String, Failure>>),
    /// Nobody watches, an idle agent may leave.
    Rest,
    // The rest comes from work the session started itself.
    Opened(Result<Connection, Failure>),
    Acknowledged(EntryId, Outcome),
    Past((Vec<PastItem>, Option<Failure>)),
    Scan,
    Found(Vec<Leftover>),
    Checked(Outcome),
    /// This account checks the task now.
    Passing(String),
    Handed(Result<Handed, Failure>),
    /// The limit has started over.
    Renewed,
    JobEnded(String, Option<Job>),
}

/// The state of a session together with its last answer.
pub(crate) struct Report {
    pub state: SessionState,
    pub answer: Option<String>,
}

// A transfer in progress. The state from before returns when it fails.
struct Passage {
    entry: EntryId,
    before: SessionState,
}

// A question of the tool together with the step that waits for its answer.
enum Request {
    Tool { id: String, item: Option<String> },
    Job { id: String, command: String, reply: Reply<Result<String, Failure>> },
    Helper(Reply<Outcome>),
}

/// The outside end of a running session.
pub(crate) struct Handle {
    pub orders: Sender<Order>,
    pub session: watch::Receiver<Session>,
}

struct Runner {
    tools: Arc<Tools>,
    folder: String,
    session: watch::Sender<Session>,
    line: Timeline,
    inbox: WeakSender<Order>,
    link: Option<Arc<dyn AgentLink>>,
    // Opens the jobs to the agent as long as it is connected.
    pass: Option<Pass>,
    events: Option<Receiver<AgentEvent>>,
    // A message that waits until its agent has started.
    queued: Option<(EntryId, String)>,
    requests: HashMap<EntryId, Request>,
    stop_by: Option<Instant>,
    scan_due: bool,
    // The wait for a limit or the check of another agent.
    pending: Option<AbortHandle>,
    passage: Option<Passage>,
}

/// Starts a new session together with its agent. A first message leaves as soon as the agent is ready.
pub(crate) fn begin(tools: Arc<Tools>, folder: String, session: Session, first: Option<String>) -> Result<Handle, Failure> {
    let (handle, mut runner, orders) = build(tools, folder, session, Vec::new());
    if let Some(text) = first {
        runner.queued = Some((runner.write(&text)?, text));
    }
    runner.open();
    tokio::spawn(runner.run(orders));
    Ok(handle)
}

/// Brings a stored session back without starting its agent.
pub(crate) fn restore(tools: Arc<Tools>, folder: String, mut session: Session) -> Result<Handle, Failure> {
    let mut entries = tools.store.entries(&session)?;
    session.state = session.state.after_crash();
    tools.store.save_session(&session)?;
    for entry in &mut entries {
        if entry.body.abandon() {
            tools.store.save_entry(&session, entry)?;
        }
    }
    // Without a message the tool has nothing to remember.
    let now = session.source.clone().map(|source| Leg { tool: session.tool, account: session.account.clone(), source });
    let legs: Vec<Leg> = session.past.iter().cloned().chain(now).filter(|_| !entries.is_empty()).collect();
    let (handle, mut runner, orders) = build(tools, folder, session, entries);
    if !legs.is_empty() {
        let (tools, folder) = (runner.tools.clone(), runner.folder.clone());
        runner.later(async move { Order::Past(histories(&tools, &folder, legs).await) });
    }
    runner.recall_jobs();
    runner.scan();
    if runner.session.borrow().is_busy() {
        runner.wait();
    }
    tokio::spawn(runner.run(orders));
    Ok(handle)
}

fn build(tools: Arc<Tools>, folder: String, session: Session, entries: Vec<Entry>) -> (Handle, Runner, Receiver<Order>) {
    let (tx, orders) = channel(64);
    let line = Timeline::new(session.id.clone(), View { state: session.state, entries, leftovers: Vec::new(), fill: None });
    let (session, seen) = watch::channel(session);
    let runner = Runner {
        tools,
        folder,
        session,
        line,
        inbox: tx.downgrade(),
        link: None,
        pass: None,
        events: None,
        queued: None,
        requests: HashMap::new(),
        stop_by: None,
        scan_due: false,
        pending: None,
        passage: None,
    };
    (Handle { orders: tx, session: seen }, runner, orders)
}

impl Runner {
    // The loop ends when the last outside handle is gone, which also ends the agent.
    async fn run(mut self, mut orders: Receiver<Order>) {
        loop {
            tokio::select! {
                order = orders.recv() => match order {
                    Some(order) => self.obey(order),
                    None => break,
                },
                event = next(&mut self.events) => self.hear(event),
                () = until(self.stop_by) => self.force_stop(),
            }
        }
        self.halt();
    }

    // Runs slow work beside the session and brings its result back as an order.
    fn later(&self, work: impl Future<Output = Order> + Send + 'static) {
        let inbox = self.inbox.clone();
        tokio::spawn(async move {
            let order = work.await;
            if let Some(inbox) = inbox.upgrade() {
                let _ = inbox.send(order).await;
            }
        });
    }

    // --- Orders ---

    // A client that left before its answer arrived is no reason to fail.
    fn obey(&mut self, order: Order) {
        match order {
            Order::Attach(after, reply) => drop(reply.send(self.line.attach(after))),
            Order::Send(text, reply) => drop(reply.send(self.send(text))),
            Order::Answer(entry, decision, reply) => drop(reply.send(self.answer(&entry, decision))),
            Order::Stop(reply) => drop(reply.send(self.stop())),
            Order::Terminate(reply) => drop(reply.send(self.terminate())),
            Order::Retry(reply) => drop(reply.send(self.retry())),
            Order::End(reply) => drop(reply.send(self.end())),
            Order::Policy(policy, reply) => drop(reply.send(self.set_policy(policy))),
            Order::HandOff(account, reply) => drop(reply.send(self.hand_off(account))),
            Order::Rest if !self.session.borrow().is_busy() => self.let_go(),
            Order::Rest => {}
            Order::Opened(result) => self.opened(result),
            Order::Acknowledged(entry, result) => self.acknowledged(&entry, result),
            Order::Past((items, problem)) => self.recall(items, problem),
            Order::Scan => self.scan(),
            Order::Found(list) => self.found(list),
            Order::Checked(Ok(())) => {}
            Order::Checked(Err(failure)) => self.notice(failure.code, failure.detail),
            Order::Passing(name) => self.passing(&name),
            Order::Handed(result) => self.handed(result),
            Order::Renewed => self.renewed(),
            Order::StartJob(command, reply) => self.ask_job(command, reply),
            Order::AskHelper { account, tool, task, reply } => self.ask_helper(Operation::Helper { account, tool, task }, reply),
            Order::Helper { session, account, task, progress } => {
                let source = format!("helper:{session}");
                self.put(&source, Body::Helper { session, account, task, progress });
            }
            Order::Report(reply) => drop(reply.send(Report { state: self.state(), answer: self.last_answer() })),
            Order::Said(quote, reply) => drop(reply.send(said(&self.line.view.entries, &quote))),
            Order::JobEnded(id, job) => self.job_ended(&id, job),
        }
    }

    // The message is stored before anything else happens, a crash cannot lose it.
    fn send(&mut self, text: String) -> Outcome {
        if !matches!(self.state(), SessionState::Ready | SessionState::Interrupted | SessionState::AwaitingQuota) {
            return Err(Failure::safe("session_busy", "the session cannot take a message now"));
        }
        let id = self.write(&text)?;
        self.halt();
        self.go(id, text);
        Ok(())
    }

    fn go(&mut self, id: EntryId, text: String) {
        if self.state() != SessionState::Working {
            self.advance(SessionState::Working);
        }
        if self.link.is_some() {
            self.deliver(id, text);
        } else {
            self.queued = Some((id, text));
            self.open();
        }
    }

    // Stores a message and names the session after the first one.
    fn write(&mut self, text: &str) -> Result<EntryId, Failure> {
        let entry = Entry { id: EntryId(new_id()), source: None, body: Body::User { text: text.into(), delivery: Delivery::Pending } };
        self.tools.store.save_entry(&self.session.borrow(), &entry)?;
        let id = entry.id.clone();
        self.line.publish(Change::Entry(entry));
        if self.session.borrow().title.is_empty() {
            let title = text.lines().next().unwrap_or_default().chars().take(TITLE).collect();
            self.session.send_modify(|s| s.title = title);
        }
        Ok(id)
    }

    fn deliver(&self, id: EntryId, text: String) {
        let Some(link) = self.link.clone() else { return };
        self.later(async move {
            let result = link.send(&id, &text).await;
            Order::Acknowledged(id, result)
        });
    }

    fn answer(&mut self, id: &EntryId, decision: Decision) -> Outcome {
        let gone = || Failure::safe("approval_closed", "the request no longer waits for an answer");
        let link = self.link.clone().ok_or_else(gone)?;
        match self.requests.remove(id).ok_or_else(gone)? {
            // Nobody would know about a job that starts after its agent gave up.
            Request::Job { id: job, reply, .. } if reply.is_closed() => {
                self.decide(id, Decision::Expired);
                self.pass(Some(&jobs::source(&job)), Progress::Waiting, Progress::Declined);
            }
            Request::Job { id: job, command, reply } => {
                self.decide(id, decision);
                let _ = reply.send(self.decide_job(&job, &command, decision));
            }
            Request::Helper(reply) => {
                let gone = reply.is_closed();
                self.decide(id, if gone { Decision::Expired } else { decision });
                let refused = || Failure::safe("helper_declined", "the user does not allow this helper");
                let _ = reply.send(if decision == Decision::Accepted { Ok(()) } else { Err(refused()) });
            }
            Request::Tool { id: asked, item } => {
                self.decide(id, decision);
                if decision == Decision::Accepted {
                    self.pass(item.as_deref(), Progress::Waiting, Progress::Running);
                }
                self.later(async move { Order::Checked(link.answer(&asked, decision).await) });
            }
        }
        if self.requests.is_empty() {
            self.advance(SessionState::Working);
        }
        Ok(())
    }

    fn stop(&mut self) -> Outcome {
        match self.state() {
            SessionState::HandingOff => {
                self.passed(Progress::Declined, String::new());
                self.advance(SessionState::Interrupted);
                return Ok(());
            }
            SessionState::AwaitingQuota => return self.set_policy(QuotaPolicy::Ask),
            _ => {}
        }
        if !matches!(self.state(), SessionState::Working | SessionState::AwaitingApproval) {
            return Err(Failure::safe("nothing_to_stop", "the session is not working"));
        }
        match self.link.clone() {
            Some(link) => {
                self.stop_by.get_or_insert(Instant::now() + STOP_LIMIT);
                self.later(async move { Order::Checked(link.interrupt().await) });
            }
            // The agent is still starting, so the message has not left yet.
            None => {
                self.drop_queued();
                self.advance(SessionState::Interrupted);
            }
        }
        Ok(())
    }

    // Allowed during a turn as well, the list holds only commands from before it.
    fn terminate(&mut self) -> Outcome {
        let (list, tools, session) = (self.line.view.leftovers.clone(), self.tools.clone(), self.session.borrow().clone());
        self.later(async move {
            tools.processes.terminate(&list).await;
            Order::Found(leftovers(tools, session).await)
        });
        Ok(())
    }

    fn retry(&mut self) -> Outcome {
        if self.state() != SessionState::Failed {
            return Err(Failure::safe("session_busy", "the session has not failed"));
        }
        self.advance(SessionState::Starting);
        self.open();
        Ok(())
    }

    fn end(&mut self) -> Outcome {
        if self.session.borrow().is_busy() {
            return Err(Failure::safe("session_busy", "stop the session first"));
        }
        self.halt();
        self.let_go();
        jobs::stop_all(&self.tools.jobs, &self.session.borrow().id);
        if self.state() != SessionState::Ended {
            self.advance(SessionState::Ended);
        }
        Ok(())
    }

    // --- Continuity ---

    fn set_policy(&mut self, policy: QuotaPolicy) -> Outcome {
        self.session.send_modify(|s| s.policy = policy);
        self.save();
        if self.state() == SessionState::AwaitingQuota {
            self.halt();
            self.limited();
        }
        Ok(())
    }

    fn hand_off(&mut self, account: AccountId) -> Outcome {
        let state = self.state();
        if !matches!(state, SessionState::Ready | SessionState::Interrupted | SessionState::AwaitingQuota) {
            return Err(Failure::safe("session_busy", "stop the session first"));
        }
        if self.session.borrow().account.as_ref() == Some(&account) {
            return Err(Failure::safe("handoff_same_account", "the session already uses this account"));
        }
        self.halt();
        self.transfer(Target::One(account));
        Ok(())
    }

    // Decides what follows a used up account.
    fn limited(&mut self) {
        let policy = self.session.borrow().policy;
        if let QuotaPolicy::HandOff { order, other_tools } = policy {
            return self.transfer(Target::Best { order, other_tools });
        }
        if self.state() != SessionState::AwaitingQuota {
            self.advance(SessionState::AwaitingQuota);
        }
        if policy == QuotaPolicy::Wait {
            self.wait();
        }
    }

    // Work that ends with an order and can be called off.
    fn pend(&mut self, work: impl Future<Output = Order> + Send + 'static) {
        self.halt();
        let inbox = self.inbox.clone();
        let task = tokio::spawn(async move {
            let order = work.await;
            if let Some(inbox) = inbox.upgrade() {
                let _ = inbox.send(order).await;
            }
        });
        self.pending = Some(task.abort_handle());
    }

    fn halt(&mut self) {
        self.pending.take().inspect(AbortHandle::abort);
    }

    fn wait(&mut self) {
        let (accounts, account) = (self.tools.accounts.clone(), self.session.borrow().account.clone());
        self.pend(async move {
            let mut end = None;
            loop {
                let now = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
                if end.is_none_or(|end| now >= end) {
                    let usage = match &account {
                        Some(id) => accounts.usage(id, true).await.ok(),
                        None => None,
                    };
                    // The first look only finds the time, a turn has just failed.
                    match usage {
                        Some(usage) if end.is_some() && !usage.is_full() => return Order::Renewed,
                        None if end.is_some() && account.is_none() => return Order::Renewed,
                        usage => end = Some(usage.and_then(|u| u.free_at()).unwrap_or(now + BLIND).max(now + 1)),
                    }
                }
                let left = end.map_or(0, |end| end - now).max(1) as u64;
                sleep(NAP.min(Duration::from_secs(left))).await;
            }
        });
    }

    // The message of the core is no entry, the user did not write it.
    fn renewed(&mut self) {
        self.pending = None;
        if self.state() == SessionState::AwaitingQuota {
            self.notice("quota_renewed", String::new());
            let text = handoff::resume(&self.checkpoint());
            self.go(EntryId(new_id()), text);
        }
    }

    fn transfer(&mut self, target: Target) {
        // A turn that has just ended leads to the wait for the limit, not back into the turn.
        let before = if self.state() == SessionState::Working { SessionState::AwaitingQuota } else { self.state() };
        if matches!(before, SessionState::Ready | SessionState::Interrupted) {
            self.advance(SessionState::Working);
        }
        self.advance(SessionState::HandingOff);
        let session = self.session.borrow().clone();
        let from = session.account.as_ref().and_then(|id| self.tools.accounts.get(id).ok()).map(|a| a.name).unwrap_or_default();
        let entry = self.add(None, Body::Handoff { from, to: String::new(), progress: Progress::Running, detail: String::new() });
        self.passage = Some(Passage { entry, before });
        let entries = self.line.view.entries.clone();
        let transfer = Transfer { tools: self.tools.clone(), session, folder: self.folder.clone(), entries, target, inbox: self.inbox.clone() };
        self.pend(async move { Order::Handed(transfer.run().await) });
    }

    fn passing(&mut self, name: &str) {
        if let Some(id) = self.passage.as_ref().map(|p| p.entry.clone()) {
            self.change(&id, |body| {
                if let Body::Handoff { to, .. } = body {
                    *to = name.into();
                }
            });
        }
    }

    // Closes the entry of the transfer and returns the state from before it.
    fn passed(&mut self, outcome: Progress, found: String) -> Option<SessionState> {
        self.halt();
        let Passage { entry, before } = self.passage.take()?;
        self.change(&entry, |body| {
            if let Body::Handoff { progress, detail, .. } = body {
                (*progress, *detail) = (outcome, found);
            }
        });
        Some(before)
    }

    fn handed(&mut self, result: Result<Handed, Failure>) {
        let (progress, detail) = match &result {
            Ok(handed) => (Progress::Completed, handed.summary.clone()),
            Err(failure) => (Progress::Failed, failure.detail.clone()),
        };
        // A stop may have come first.
        let Some(before) = self.passed(progress, detail) else { return };
        self.advance(SessionState::Working);
        match result {
            Ok(handed) => {
                self.take_over(handed);
                if before == SessionState::Ready {
                    self.advance(SessionState::Ready);
                } else {
                    self.go(EntryId(new_id()), TAKE_OVER.into());
                }
            }
            Err(failure) => {
                self.notice(failure.code, failure.detail);
                self.advance(before);
                let waits = before == SessionState::AwaitingQuota && self.session.borrow().policy != QuotaPolicy::Ask;
                if waits && failure.code == "handoff_blocked" {
                    // Asking again would end the same way, the user has to look at it.
                    self.session.send_modify(|s| s.policy = QuotaPolicy::Ask);
                    self.save();
                    self.line.publish(Change::State(before));
                } else if waits {
                    self.wait();
                }
            }
        }
    }

    fn take_over(&mut self, handed: Handed) {
        let old = self.session.borrow().clone();
        if let Some(link) = self.link.take()
            && !handed.running.is_empty()
        {
            tokio::spawn(handoff::hold(link, self.events.take(), self.tools.clone(), old.clone(), handed.running));
        }
        self.let_go();
        self.session.send_modify(|s| {
            s.past.extend(old.source.map(|source| Leg { tool: old.tool, account: old.account, source }));
            (s.tool, s.account, s.source) = (handed.account.tool, Some(handed.account.id), Some(handed.source));
        });
        self.save();
        self.scan();
    }

    // Answers can be missing after a restart, then the stored ones help out.
    fn checkpoint(&self) -> Checkpoint {
        let mut found = handoff::checkpoint(&self.line.view.entries, &self.line.view.leftovers);
        if found.answer.is_none() {
            found.answer = self.tools.checkpoints.checkpoint(&self.session.borrow()).ok().flatten().and_then(|c| c.answer);
        }
        found
    }

    // --- Agent ---

    fn open(&mut self) {
        let session = self.session.borrow().clone();
        // A side question may change nothing and has no use for the core.
        self.pass = (session.kind != SessionKind::Question).then(|| self.tools.keys.give(&session.id, Access::Normal));
        let home = self.tools.home(session.account.as_ref());
        let request = OpenRequest {
            session: session.id.clone(),
            home: home.as_ref().ok().cloned().flatten(),
            folder: self.folder.clone(),
            source: session.source.clone(),
            name: session.id.0.clone(),
            approvals: session.approvals,
            kind: session.kind,
            access: Access::Normal,
            checked: !session.past.is_empty(),
            bridge: self.pass.as_ref().and_then(|pass| pass.bridge(session.kind)),
        };
        let adapter = home.and_then(|_| self.tools.adapter(session.tool));
        drop(session);
        self.later(async move {
            Order::Opened(match adapter {
                Ok(adapter) => adapter.open(request).await,
                Err(failure) => Err(failure),
            })
        });
    }

    fn opened(&mut self, result: Result<Connection, Failure>) {
        match result {
            Ok(connection) => {
                self.link = Some(connection.link);
                self.events = Some(connection.events);
                self.session.send_modify(|s| s.source = Some(connection.source));
                if self.state() == SessionState::Starting {
                    self.advance(SessionState::Ready);
                } else {
                    self.save();
                }
                if let Some((id, text)) = self.queued.take() {
                    if self.state() == SessionState::Ready {
                        self.advance(SessionState::Working);
                    }
                    self.deliver(id, text);
                }
            }
            Err(failure) => {
                self.drop_queued();
                self.notice(failure.code, failure.detail);
                if self.state().is_active() {
                    self.advance(SessionState::Failed);
                }
            }
        }
    }

    // Dropping the link ends the process of the tool.
    fn let_go(&mut self) {
        self.link = None;
        self.pass = None;
        self.events = None;
        self.requests.clear();
        self.stop_by = None;
    }

    fn drop_queued(&mut self) {
        if let Some((id, _)) = self.queued.take() {
            self.mark(&id, Delivery::Failed);
        }
    }

    fn acknowledged(&mut self, id: &EntryId, result: Outcome) {
        match result {
            Ok(()) => self.mark(id, Delivery::Delivered),
            Err(failure) => {
                // Only a refusal proves that the message had no effect.
                self.mark(id, if failure.retry { Delivery::Failed } else { Delivery::Unknown });
                self.notice(failure.code, failure.detail);
                if self.link.is_some() && self.state() == SessionState::Working {
                    self.stop_by = None;
                    self.advance(SessionState::Ready);
                }
            }
        }
    }

    fn hear(&mut self, event: Option<AgentEvent>) {
        match event.unwrap_or(AgentEvent::Closed { detail: String::new() }) {
            AgentEvent::Text { item, text } => {
                let entry = self.step(&item, || Body::Agent { text: Some(String::new()), finished: false });
                self.line.publish(Change::Text { entry, text });
            }
            AgentEvent::TextFinished { item, text } => self.put(&item, Body::Agent { text: Some(text), finished: true }),
            AgentEvent::CommandStarted { item, command } => {
                self.put(&item, Body::Command { command, output: String::new(), progress: Progress::Running, exit_code: None });
            }
            AgentEvent::CommandOutput { item, text } => {
                if let Some(entry) = self.find(&item).map(|e| e.id.clone()) {
                    self.line.publish(Change::Text { entry, text });
                }
            }
            AgentEvent::CommandFinished { item, command, output, progress, exit_code } => {
                let seen = match self.find(&item).map(|e| &e.body) {
                    Some(Body::Command { output, .. }) => output.clone(),
                    _ => String::new(),
                };
                let mut kept = String::new();
                crate::timeline::push_tail(&mut kept, &output.unwrap_or(seen));
                self.put(&item, Body::Command { command, output: kept, progress, exit_code });
            }
            AgentEvent::Files { item, paths, progress } => self.put(&item, Body::Files { paths, progress }),
            AgentEvent::Activity { item, label } => self.put(&item, Body::Activity { label }),
            AgentEvent::ApprovalAsked { request, item, operation, reason } => {
                self.pass(item.as_deref(), Progress::Running, Progress::Waiting);
                let id = self.add(None, Body::Approval(Approval { operation, reason, decision: None }));
                self.requests.insert(id, Request::Tool { id: request, item });
                if self.state() == SessionState::Working {
                    self.advance(SessionState::AwaitingApproval);
                }
            }
            AgentEvent::ApprovalClosed { request } => {
                if let Some(id) = self.requests.iter().find(|(_, r)| matches!(r, Request::Tool { id, .. } if *id == request)).map(|(id, _)| id.clone()) {
                    self.requests.remove(&id);
                    self.decide(&id, Decision::Expired);
                    if self.requests.is_empty() && self.state() == SessionState::AwaitingApproval {
                        self.advance(SessionState::Working);
                    }
                }
            }
            AgentEvent::ToolStartup { name, status, detail } => self.line.publish(Change::Tool { name, status, detail }),
            AgentEvent::Notice { code, detail } => self.notice(code, detail),
            AgentEvent::Filled(fill) => self.line.publish(Change::Filled(fill)),
            AgentEvent::TurnEnded(end) => self.turn_ended(end),
            AgentEvent::Closed { detail } => {
                self.let_go();
                if self.state().is_active() {
                    self.notice("agent_closed", detail);
                    self.settle(Delivery::Unknown);
                    self.advance(SessionState::Interrupted);
                    self.scan();
                }
            }
        }
    }

    fn turn_ended(&mut self, end: TurnEnd) {
        let stopped = self.stop_by.take().is_some() || end == TurnEnd::Interrupted;
        self.settle(Delivery::Delivered);
        self.requests.clear();
        if self.state() == SessionState::AwaitingApproval && end != TurnEnd::Interrupted {
            self.advance(SessionState::Working);
        }
        let saved = self.tools.checkpoints.save_checkpoint(&self.session.borrow(), &self.checkpoint());
        self.report(saved);
        let task = self.session.borrow().kind != SessionKind::Question;
        match end {
            _ if !self.state().is_active() => {}
            TurnEnd::Interrupted => self.advance(SessionState::Interrupted),
            TurnEnd::Completed => self.advance(SessionState::Ready),
            TurnEnd::Failed { code: code @ "quota_exhausted", detail } if task => {
                self.notice(code, detail);
                self.limited();
            }
            // The tool is still there and can take the next message.
            TurnEnd::Failed { code, detail } => {
                self.notice(code, detail);
                self.advance(SessionState::Ready);
            }
        }
        if stopped {
            self.later(async {
                sleep(SETTLE).await;
                Order::Scan
            });
        } else if self.scan_due {
            self.scan();
        }
    }

    fn force_stop(&mut self) {
        self.let_go();
        self.notice("agent_forced", String::new());
        self.settle(Delivery::Unknown);
        self.advance(SessionState::Interrupted);
        self.scan();
    }

    // --- Jobs ---

    fn ask_job(&mut self, command: String, reply: Reply<Result<String, Failure>>) {
        if self.link.is_none() || !matches!(self.state(), SessionState::Working | SessionState::AwaitingApproval) {
            let _ = reply.send(Err(Failure::safe("session_busy", "the session is not working")));
            return;
        }
        // An agent repeats the ID, so it is short. It only has to be unique within the session.
        let id: String = new_id().chars().take(8).collect();
        self.put_job(&id, command.clone(), String::new(), Progress::Waiting, None);
        let operation = Operation::Command { command: command.clone(), folder: Some(self.folder.clone()) };
        let entry = self.add(None, Body::Approval(Approval { operation, reason: None, decision: None }));
        self.requests.insert(entry, Request::Job { id, command, reply });
        if self.state() == SessionState::Working {
            self.advance(SessionState::AwaitingApproval);
        }
    }

    fn ask_helper(&mut self, operation: Operation, reply: Reply<Outcome>) {
        if self.link.is_none() || !matches!(self.state(), SessionState::Working | SessionState::AwaitingApproval) {
            let _ = reply.send(Err(Failure::safe("session_busy", "the session is not working")));
            return;
        }
        let entry = self.add(None, Body::Approval(Approval { operation, reason: None, decision: None }));
        self.requests.insert(entry, Request::Helper(reply));
        if self.state() == SessionState::Working {
            self.advance(SessionState::AwaitingApproval);
        }
    }

    fn last_answer(&self) -> Option<String> {
        self.line.view.entries.iter().rev().find_map(|entry| match &entry.body {
            Body::Agent { text, .. } => text.clone(),
            _ => None,
        })
    }

    fn decide_job(&mut self, id: &str, command: &str, decision: Decision) -> Result<String, Failure> {
        if decision != Decision::Accepted {
            self.pass(Some(&jobs::source(id)), Progress::Waiting, Progress::Declined);
            return Err(Failure::safe("job_declined", "the user does not allow this job"));
        }
        let started = self.tools.jobs.start(&self.session.borrow().id, id, command, &self.folder);
        let progress = if started.is_ok() { Progress::Running } else { Progress::Failed };
        self.pass(Some(&jobs::source(id)), Progress::Waiting, progress);
        started?;
        self.watch(id.into());
        Ok(id.into())
    }

    fn put_job(&mut self, id: &str, command: String, text: String, progress: Progress, exit_code: Option<i32>) {
        let mut output = String::new();
        crate::timeline::push_tail(&mut output, &text);
        self.put(&jobs::source(id), Body::Command { command, output, progress, exit_code: exit_code.map(Into::into) });
    }

    // Jobs go on while the session is closed, so a restored session asks what became of them.
    fn recall_jobs(&mut self) {
        let list = self.tools.jobs.list(&self.session.borrow().id);
        for job in list {
            if job.state == JobState::Running {
                self.put_job(&job.id, job.command, String::new(), Progress::Running, None);
            }
            self.watch(job.id);
        }
    }

    fn watch(&self, id: String) {
        let (inbox, jobs, session) = (self.inbox.clone(), self.tools.jobs.clone(), self.session.borrow().id.clone());
        tokio::spawn(async move {
            loop {
                let job = jobs::look(&jobs, &session, &id).await;
                let Some(inbox) = inbox.upgrade() else { return };
                if job.as_ref().is_none_or(|job| job.state != JobState::Running) {
                    let _ = inbox.send(Order::JobEnded(id, job)).await;
                    return;
                }
                drop(inbox);
                sleep(LOOK).await;
            }
        });
    }

    fn job_ended(&mut self, id: &str, job: Option<Job>) {
        let Some(job) = job else { return self.pass(Some(&jobs::source(id)), Progress::Running, Progress::Unknown) };
        let (progress, code) = match job.state {
            JobState::Finished(0) => (Progress::Completed, Some(0)),
            JobState::Finished(code) => (Progress::Failed, Some(code)),
            JobState::Running | JobState::Lost => (Progress::Unknown, None),
        };
        self.put_job(id, job.command, job.output, progress, code);
    }

    // --- Leftover commands ---

    fn scan(&self) {
        let (tools, session) = (self.tools.clone(), self.session.borrow().clone());
        self.later(async move { Order::Found(leftovers(tools, session).await) });
    }

    // During a turn new commands are expected, so only the known ones are checked and the full
    // list waits for the end of the turn.
    fn found(&mut self, mut list: Vec<Leftover>) {
        self.scan_due = self.state().is_active();
        if self.scan_due {
            list.retain(|l| self.line.view.leftovers.contains(l));
        }
        if list != self.line.view.leftovers {
            self.line.publish(Change::Leftovers(list));
        }
    }

    // --- History ---

    // The answers come from the tool. Its history also settles whether a message arrived whose
    // acknowledgement was lost.
    fn recall(&mut self, items: Vec<PastItem>, problem: Option<Failure>) {
        let complete = problem.is_none();
        if let Some(failure) = problem {
            self.line.publish(Change::Entry(notice(failure.code, failure.detail)));
        }
        let unsure: Vec<EntryId> =
            self.line.view.entries.iter().filter(|e| matches!(e.body, Body::User { delivery: Delivery::Unknown, .. })).map(|e| e.id.clone()).collect();
        // A history without IDs proves nothing, then the message stays uncertain.
        let certain = complete && !items.iter().any(|i| matches!(i, PastItem::User { sent_as: None }));
        for id in unsure {
            if items.iter().any(|i| matches!(i, PastItem::User { sent_as: Some(s) } if *s == id.0)) {
                self.mark(&id, Delivery::Delivered);
            } else if certain {
                self.mark(&id, Delivery::Failed);
            }
        }
        for item in items {
            match item {
                PastItem::Agent { item, text } => self.put(&item, Body::Agent { text: Some(text), finished: true }),
                PastItem::Command { item, output } => self.recall_output(&item, &output),
                PastItem::User { .. } => {}
            }
        }
    }

    fn recall_output(&mut self, item: &str, past: &str) {
        let Some(id) = self.find(item).map(|e| e.id.clone()) else { return };
        self.change(&id, |body| {
            if let Body::Command { output, .. } = body
                && output.is_empty()
            {
                crate::timeline::push_tail(output, past);
            }
        });
    }

    // --- Entries ---

    fn state(&self) -> SessionState {
        self.session.borrow().state
    }

    fn find(&self, item: &str) -> Option<&Entry> {
        self.line.view.entries.iter().rev().find(|e| e.source.as_deref() == Some(item))
    }

    // Returns the entry of a step and creates it when the step is new.
    fn step(&mut self, item: &str, body: impl FnOnce() -> Body) -> EntryId {
        match self.find(item) {
            Some(entry) => entry.id.clone(),
            None => self.add(Some(item.into()), body()),
        }
    }

    fn put(&mut self, item: &str, body: Body) {
        match self.find(item) {
            Some(entry) if entry.body == body => {}
            Some(entry) => self.store(Entry { body, ..entry.clone() }),
            None => drop(self.add(Some(item.into()), body)),
        }
    }

    fn add(&mut self, source: Option<String>, body: Body) -> EntryId {
        let entry = Entry { id: EntryId(new_id()), source, body };
        let id = entry.id.clone();
        self.store(entry);
        id
    }

    // The conversation goes on when storage fails, but the user learns about it.
    fn store(&mut self, entry: Entry) {
        let saved = self.tools.store.save_entry(&self.session.borrow(), &entry);
        self.line.publish(Change::Entry(entry));
        self.report(saved);
    }

    fn save(&mut self) {
        let saved = self.tools.store.save_session(&self.session.borrow());
        self.report(saved);
    }

    fn report(&mut self, saved: Outcome) {
        if let Err(failure) = saved {
            tracing::error!(session = %self.session.borrow().id, %failure, "a record could not be stored");
            self.line.publish(Change::Entry(notice(failure.code, failure.detail)));
        }
    }

    fn notice(&mut self, code: &str, detail: String) {
        tracing::warn!(session = %self.session.borrow().id, code, detail, "notice");
        self.store(notice(code, detail));
    }

    fn change(&mut self, id: &EntryId, edit: impl FnOnce(&mut Body)) {
        if let Some(mut entry) = self.line.view.entries.iter().rev().find(|e| e.id == *id).cloned() {
            let before = entry.body.clone();
            edit(&mut entry.body);
            if entry.body != before {
                self.store(entry);
            }
        }
    }

    // Moves a step on when it is in the expected state.
    fn pass(&mut self, item: Option<&str>, from: Progress, to: Progress) {
        let Some(id) = item.and_then(|i| self.find(i)).map(|e| e.id.clone()) else { return };
        self.change(&id, |body| {
            if let Body::Command { progress, .. } | Body::Files { progress, .. } = body
                && *progress == from
            {
                *progress = to;
            }
        });
    }

    fn mark(&mut self, id: &EntryId, to: Delivery) {
        self.change(id, |body| {
            if let Body::User { delivery, .. } = body {
                *delivery = to;
            }
        });
    }

    fn decide(&mut self, id: &EntryId, to: Decision) {
        self.change(id, |body| {
            if let Body::Approval(approval) = body {
                approval.decision = Some(to);
            }
        });
    }

    // Nothing may look unfinished once the turn is over. Only jobs and helpers go on without the agent.
    fn settle(&mut self, sent: Delivery) {
        for mut entry in self.line.view.entries.clone().into_iter().rev().take(200) {
            if let Body::User { delivery: d @ Delivery::Pending, .. } = &mut entry.body {
                *d = sent;
                self.store(entry);
            } else if matches!(entry.body, Body::Helper { .. })
                || job_of(&entry).is_some() && matches!(entry.body, Body::Command { progress: Progress::Running, .. })
            {
                continue;
            } else if entry.body.abandon() {
                self.store(entry);
            }
        }
    }

    // A forbidden step means a wrong assumption about the tool. It is recorded and ignored, the
    // session keeps its last valid state.
    fn advance(&mut self, to: SessionState) {
        let from = self.state();
        match from.advance(to) {
            Ok(state) => {
                tracing::info!(session = %self.session.borrow().id, ?from, ?to, "state");
                self.session.send_modify(|s| s.state = state);
                self.line.publish(Change::State(state));
                self.save();
            }
            Err(error) => tracing::error!(session = %self.session.borrow().id, %error, "refused transition"),
        }
    }
}

// Lines that begin with > are quoted from a document, so they are not the words of the user.
fn said(entries: &[Entry], quote: &str) -> Option<(String, Option<String>)> {
    let plain = |text: &str| text.lines().filter(|l| !l.starts_with('>')).flat_map(str::split_whitespace).collect::<Vec<_>>().join(" ");
    let quote = plain(quote);
    let holds = |entry: &Entry| matches!(&entry.body, Body::User { text, .. } if !quote.is_empty() && plain(text).contains(&quote));
    let at = entries.iter().rposition(holds)?;
    let Body::User { text, .. } = &entries[at].body else { return None };
    let question = entries[..at].iter().rev().take_while(|e| !matches!(e.body, Body::User { .. })).find_map(|e| match &e.body {
        Body::Agent { text, .. } => text.clone(),
        _ => None,
    });
    Some((text.clone(), question))
}

fn notice(code: &str, detail: String) -> Entry {
    Entry { id: EntryId(new_id()), source: None, body: Body::Notice { code: code.into(), detail } }
}

// Reading the process list touches many small files, so it leaves the shared threads alone.
pub(crate) async fn leftovers(tools: Arc<Tools>, session: Session) -> Vec<Leftover> {
    let find = move || {
        let mut found = tools.processes.tagged(&session.id);
        // After a transfer commands of two tools can carry the same tag.
        found.retain(|p| !p.job && tools.adapter(p.tool.unwrap_or(session.tool)).is_ok_and(|a| !a.is_helper(p)));
        found.into_iter().map(|p| Leftover { pid: p.pid, born: p.born, command: p.command }).collect()
    };
    tokio::task::spawn_blocking(find).await.unwrap_or_default()
}

// Every account holds its own part of the conversation. A part that cannot be read leaves the others.
async fn histories(tools: &Tools, folder: &str, legs: Vec<Leg>) -> (Vec<PastItem>, Option<Failure>) {
    let (mut items, mut problem) = (Vec::new(), None);
    for (number, leg) in legs.into_iter().enumerate() {
        let read = async { tools.adapter(leg.tool)?.history(tools.home(leg.account.as_ref())?.as_deref(), folder, &leg.source).await };
        match read.await {
            Ok(more) if number == 0 => items.extend(more),
            // A later part begins with the check of the task, which was never shown.
            Ok(more) => {
                let mut turns = 0;
                items.extend(more.into_iter().skip_while(|item| {
                    turns += usize::from(matches!(item, PastItem::User { .. }));
                    turns < 2
                }));
            }
            Err(failure) => problem = Some(failure),
        }
    }
    (items, problem)
}

pub(crate) async fn next(events: &mut Option<Receiver<AgentEvent>>) -> Option<AgentEvent> {
    match events {
        Some(events) => events.recv().await,
        None => std::future::pending().await,
    }
}

async fn until(end: Option<Instant>) {
    match end {
        Some(end) => sleep_until(end).await,
        None => std::future::pending().await,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_words_of_the_user_count_as_said() {
        let entry = |body| Entry { id: EntryId(new_id()), source: None, body };
        let agent = |text: &str| entry(Body::Agent { text: Some(text.into()), finished: true });
        let user = |text: &str| entry(Body::User { text: text.into(), delivery: Delivery::Delivered });
        let entries = [agent("Tabs or spaces?"), user("Spaces,\n always.\n\n> Tabs are fine."), agent("Noted. Tabs are gone."), user("Thanks")];
        let (response, question) = said(&entries, "Spaces, always.").unwrap();
        assert!(response.starts_with("Spaces,") && question.as_deref() == Some("Tabs or spaces?"));
        for quote in ["Tabs are fine.", "> Tabs are fine.", "Tabs are gone.", " "] {
            assert!(said(&entries, quote).is_none(), "{quote}");
        }
    }
}
