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

use crate::contracts::{Adapters, AgentEvent, AgentLink, Connection, OpenRequest, PastItem, ProcessHost, ProviderAdapter, SessionStore, TurnEnd};
use crate::timeline::{Attached, Change, Cursor, Timeline, View};
use crate::{Failure, new_id};
use domain::{Approval, Body, Decision, Delivery, Entry, EntryId, Leftover, Progress, Session, SessionState, Tool};
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::mpsc::{Receiver, Sender, WeakSender, channel};
use tokio::sync::{oneshot, watch};
use tokio::time::{Instant, sleep, sleep_until};

// A tool that ignores a stop request for this long is ended by force.
const STOP_LIMIT: Duration = Duration::from_secs(10);
// Commands get a moment to end on their own before they count as left over.
const SETTLE: Duration = Duration::from_millis(1500);
const TITLE: usize = 60;

type Reply<T> = oneshot::Sender<T>;
type Outcome = Result<(), Failure>;

/// What a session needs from outside.
pub(crate) struct Tools {
    pub store: Arc<dyn SessionStore>,
    pub adapters: Adapters,
    pub processes: Arc<dyn ProcessHost>,
}

impl Tools {
    pub fn adapter(&self, tool: Tool) -> Result<Arc<dyn ProviderAdapter>, Failure> {
        self.adapters.get(&tool).cloned().ok_or_else(|| Failure::safe("agent_not_started", "this tool is not supported"))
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
    /// Nobody watches, an idle agent may leave.
    Rest,
    // The rest comes from work the session started itself.
    Opened(Result<Connection, Failure>),
    Acknowledged(EntryId, Outcome),
    Past(Result<Vec<PastItem>, Failure>),
    Scan,
    Found(Vec<Leftover>),
    Checked(Outcome),
}

// A question of the tool together with the step that waits for its answer.
struct Request {
    id: String,
    item: Option<String>,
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
    events: Option<Receiver<AgentEvent>>,
    // A message that waits until its agent has started.
    queued: Option<(EntryId, String)>,
    requests: HashMap<EntryId, Request>,
    stop_by: Option<Instant>,
    scan_due: bool,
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
    let source = session.source.clone().filter(|_| !entries.is_empty());
    let tool = session.tool;
    let (handle, runner, orders) = build(tools, folder, session, entries);
    if let Some(source) = source {
        let (tools, folder) = (runner.tools.clone(), runner.folder.clone());
        runner.later(async move {
            Order::Past(match tools.adapter(tool) {
                Ok(adapter) => adapter.history(&folder, &source).await,
                Err(failure) => Err(failure),
            })
        });
    }
    runner.scan();
    tokio::spawn(runner.run(orders));
    Ok(handle)
}

fn build(tools: Arc<Tools>, folder: String, session: Session, entries: Vec<Entry>) -> (Handle, Runner, Receiver<Order>) {
    let (tx, orders) = channel(64);
    let line = Timeline::new(session.id.clone(), View { state: session.state, entries, leftovers: Vec::new() });
    let (session, seen) = watch::channel(session);
    let runner = Runner {
        tools,
        folder,
        session,
        line,
        inbox: tx.downgrade(),
        link: None,
        events: None,
        queued: None,
        requests: HashMap::new(),
        stop_by: None,
        scan_due: false,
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
            Order::Rest if !self.state().is_active() => self.let_go(),
            Order::Rest => {}
            Order::Opened(result) => self.opened(result),
            Order::Acknowledged(entry, result) => self.acknowledged(&entry, result),
            Order::Past(result) => self.recall(result),
            Order::Scan => self.scan(),
            Order::Found(list) => self.found(list),
            Order::Checked(Ok(())) => {}
            Order::Checked(Err(failure)) => self.notice(failure.code, failure.detail),
        }
    }

    // The message is stored before anything else happens, a crash cannot lose it.
    fn send(&mut self, text: String) -> Outcome {
        if !matches!(self.state(), SessionState::Ready | SessionState::Interrupted) {
            return Err(Failure::safe("session_busy", "the session cannot take a message now"));
        }
        let id = self.write(&text)?;
        self.advance(SessionState::Working);
        if self.link.is_some() {
            self.deliver(id, text);
        } else {
            self.queued = Some((id, text));
            self.open();
        }
        Ok(())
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
        let request = self.requests.remove(id).ok_or_else(gone)?;
        self.decide(id, decision);
        if decision == Decision::Accepted {
            self.pass(request.item.as_deref(), Progress::Waiting, Progress::Running);
        }
        self.later(async move { Order::Checked(link.answer(&request.id, decision).await) });
        if self.requests.is_empty() {
            self.advance(SessionState::Working);
        }
        Ok(())
    }

    fn stop(&mut self) -> Outcome {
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
        if self.state().is_active() {
            return Err(Failure::safe("session_busy", "stop the session first"));
        }
        self.let_go();
        if self.state() != SessionState::Ended {
            self.advance(SessionState::Ended);
        }
        Ok(())
    }

    // --- Agent ---

    fn open(&self) {
        let session = self.session.borrow();
        let request = OpenRequest {
            session: session.id.clone(),
            folder: self.folder.clone(),
            source: session.source.clone(),
            approvals: session.approvals,
            kind: session.kind,
        };
        let adapter = self.tools.adapter(session.tool);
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
                self.requests.insert(id, Request { id: request, item });
                if self.state() == SessionState::Working {
                    self.advance(SessionState::AwaitingApproval);
                }
            }
            AgentEvent::ApprovalClosed { request } => {
                if let Some(id) = self.requests.iter().find(|(_, r)| r.id == request).map(|(id, _)| id.clone()) {
                    self.requests.remove(&id);
                    self.decide(&id, Decision::Expired);
                    if self.requests.is_empty() && self.state() == SessionState::AwaitingApproval {
                        self.advance(SessionState::Working);
                    }
                }
            }
            AgentEvent::ToolStartup { name, status, detail } => self.line.publish(Change::Tool { name, status, detail }),
            AgentEvent::Notice { code, detail } => self.notice(code, detail),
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
        match end {
            _ if !self.state().is_active() => {}
            TurnEnd::Interrupted => self.advance(SessionState::Interrupted),
            TurnEnd::Completed => self.advance(SessionState::Ready),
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
    fn recall(&mut self, result: Result<Vec<PastItem>, Failure>) {
        let items = match result {
            Ok(items) => items,
            Err(failure) => return self.line.publish(Change::Entry(notice(failure.code, failure.detail))),
        };
        let unsure: Vec<EntryId> =
            self.line.view.entries.iter().filter(|e| matches!(e.body, Body::User { delivery: Delivery::Unknown, .. })).map(|e| e.id.clone()).collect();
        // A history without IDs proves nothing, then the message stays uncertain.
        let certain = !items.iter().any(|i| matches!(i, PastItem::User { sent_as: None }));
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

    // Nothing may look unfinished once the turn is over.
    fn settle(&mut self, sent: Delivery) {
        for mut entry in self.line.view.entries.clone().into_iter().rev().take(200) {
            if let Body::User { delivery: d @ Delivery::Pending, .. } = &mut entry.body {
                *d = sent;
                self.store(entry);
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

fn notice(code: &str, detail: String) -> Entry {
    Entry { id: EntryId(new_id()), source: None, body: Body::Notice { code: code.into(), detail } }
}

// Reading the process list touches many small files, so it leaves the shared threads alone.
pub(crate) async fn leftovers(tools: Arc<Tools>, session: Session) -> Vec<Leftover> {
    let find = move || {
        let mut found = tools.processes.tagged(&session.id);
        found.retain(|p| tools.adapter(session.tool).is_ok_and(|a| !a.is_helper(p)));
        found.into_iter().map(|p| Leftover { pid: p.pid, born: p.born, command: p.command }).collect()
    };
    tokio::task::spawn_blocking(find).await.unwrap_or_default()
}

async fn next(events: &mut Option<Receiver<AgentEvent>>) -> Option<AgentEvent> {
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
