//! file: crates/core/src/server.rs
//! importable: inside the crate
//!
//! description: Accepts clients on the local socket and leaves when neither a client nor a task needs the core.

use crate::translate::{self, out};
use application::contracts::Draft;
use application::{About, Accounts, Decisions, Documents, Failure, Git, NewSession, News, Proposal, Sessions, Setup, Wanted, Workspace};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use client::{CONTRACT, Call, Frame, Reply, Request, Response};
use domain::{AccountId, Decision, EntryId, ProjectId, RulingId, RulingState, SessionId, Tool};
use std::collections::HashMap;
use std::error::Error;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::{UnixListener, UnixStream};
use tokio::signal::unix::{SignalKind, signal};
use tokio::sync::broadcast::error::RecvError;
use tokio::sync::mpsc::{Sender, channel};
use tokio::sync::{Notify, watch};
use tokio::task::JoinHandle;
use tokio::time::{Instant, interval, sleep};

const QUEUE: usize = 1024;
// A window that reloads or restarts finds the same core again.
const GRACE: Duration = Duration::from_secs(5);
const QUIET: Duration = Duration::from_millis(100);
const CHECK: Duration = Duration::from_secs(1);

struct Shared {
    workspace: Arc<Workspace>,
    sessions: Arc<Sessions>,
    accounts: Arc<Accounts>,
    documents: Documents,
    decisions: Decisions,
    git: Git,
    setup: Arc<Setup>,
    news: News,
    clients: AtomicUsize,
    left: Notify,
    // A newer client waits for this core to leave. It accepts no new work then.
    retiring: AtomicBool,
}

impl Shared {
    async fn retire(&self, stop: bool) -> Response {
        tracing::info!(stop, "a newer client asked the core to leave");
        self.retiring.store(true, Ordering::SeqCst);
        if stop {
            self.sessions.stop_all().await;
        }
        Response::Retiring { busy: !self.sessions.busy().is_empty() }
    }
}

/// The use cases a client can reach.
pub struct Offer {
    pub workspace: Arc<Workspace>,
    pub sessions: Arc<Sessions>,
    pub accounts: Arc<Accounts>,
    pub documents: Documents,
    pub decisions: Decisions,
    pub git: Git,
    pub setup: Arc<Setup>,
    pub news: News,
}

/// Serves clients until the core is no longer needed.
pub async fn serve(path: &Path, offer: Offer) -> Result<(), Box<dyn Error>> {
    // The lock proves that no other core lives, so the file is a remainder of a crash.
    let _ = std::fs::remove_file(path);
    let door = UnixListener::bind(path)?;
    let (clients, left, retiring) = (AtomicUsize::new(0), Notify::new(), AtomicBool::new(false));
    let Offer { workspace, sessions, accounts, documents, decisions, git, setup, news } = offer;
    let shared = Arc::new(Shared { workspace, sessions, accounts, documents, decisions, git, setup, news, clients, left, retiring });
    let user = rustix::process::getuid().as_raw();
    let (mut term, mut int) = (signal(SignalKind::terminate())?, signal(SignalKind::interrupt())?);
    let (mut clock, mut alone_since) = (interval(CHECK), Some(Instant::now()));
    tracing::info!("the core is ready");
    loop {
        tokio::select! {
            accepted = door.accept() => {
                let (stream, _) = accepted?;
                // The folder already keeps others out, this check covers a loosened permission.
                if stream.peer_cred()?.uid() == user {
                    shared.clients.fetch_add(1, Ordering::SeqCst);
                    alone_since = None;
                    let shared = shared.clone();
                    tokio::spawn(async move {
                        talk(stream, &shared).await;
                        shared.clients.fetch_sub(1, Ordering::SeqCst);
                        shared.left.notify_one();
                    });
                }
            }
            () = shared.left.notified() => {
                if shared.clients.load(Ordering::SeqCst) == 0 {
                    alone_since = Some(Instant::now());
                }
            }
            _ = clock.tick() => {
                if shared.retiring.load(Ordering::SeqCst) {
                    if shared.sessions.busy().is_empty() {
                        break;
                    }
                } else if alone_since.is_some_and(|since| since.elapsed() > GRACE) && rest(&shared) {
                    break;
                }
            }
            _ = term.recv() => break,
            _ = int.recv() => break,
        }
    }
    let _ = std::fs::remove_file(path);
    tracing::info!("the core leaves");
    Ok(())
}

// Closes everything that does no work. Returns true when nothing is left to do.
fn rest(shared: &Shared) -> bool {
    let busy = shared.sessions.rest();
    for project in shared.workspace.opened().iter().filter(|p| !busy.contains(p)) {
        shared.workspace.close(project);
    }
    busy.is_empty()
}

// --- One client ---

// Requests are answered one after another. Slow work never runs inside a request, so a waiting
// client is not held up.
async fn talk(stream: UnixStream, shared: &Shared) {
    let (input, mut output) = stream.into_split();
    let (tx, mut frames) = channel::<Frame>(QUEUE);
    let writer = tokio::spawn(async move {
        while let Some(frame) = frames.recv().await {
            let Ok(line) = serde_json::to_string(&frame) else { continue };
            if output.write_all((line + "\n").as_bytes()).await.is_err() {
                break;
            }
        }
    });
    // Dropped when the client leaves.
    let (left, _) = watch::channel(());
    let mut watched = HashMap::new();
    let mut folders: HashMap<String, JoinHandle<()>> = HashMap::new();
    let mut greeted = false;
    let mut lines = BufReader::new(input).lines();
    while let Ok(Some(line)) = lines.next_line().await {
        let Ok(Call { id, request }) = serde_json::from_str(&line) else {
            tracing::warn!("a client sent an unreadable request");
            break;
        };
        tracing::debug!(id, kind = kind(&request), "request");
        let answer = match request {
            Request::Retire { stop } => Ok(shared.retire(stop).await),
            Request::Hello { .. } if shared.retiring.load(Ordering::SeqCst) => Err(Failure::new("contract_mismatch", "the running core is about to leave")),
            Request::Hello { contract } if contract == CONTRACT => {
                greeted = true;
                Ok(Response::Done)
            }
            // An older window must not end the core of a newer one.
            Request::Hello { contract } => {
                let code = if contract < CONTRACT { "window_outdated" } else { "contract_mismatch" };
                Err(Failure::new(code, format!("the running core uses contract {CONTRACT}")))
            }
            _ if !greeted => Err(Failure::safe("contract_mismatch", "the first request must be hello")),
            Request::StartSession { .. } | Request::Send { .. } | Request::StartJob { .. } | Request::StartHelper { .. } | Request::RunInstall { .. }
                if shared.retiring.load(Ordering::SeqCst) =>
            {
                Err(Failure::safe("core_retiring", "a newer window waits for this core to leave"))
            }
            Request::Attach { project, session, after } => {
                let (project, session) = (ProjectId(project), SessionId(session));
                match shared.sessions.attach(&project, &session, after.map(translate::cursor)).await {
                    Ok(attached) => {
                        let reply = Response::Attached {
                            cursor: out(attached.cursor),
                            view: attached.view.map(out),
                            missed: attached.missed.into_iter().map(out).collect(),
                        };
                        // The reply enters the queue before the first event can.
                        if tx.send(Frame::Reply { id, reply: Reply::Ok(reply) }).await.is_err() {
                            break;
                        }
                        let old: Option<JoinHandle<()>> = watched.insert(session.0.clone(), tokio::spawn(forward(session, attached.events, tx.clone())));
                        old.inspect(JoinHandle::abort);
                        continue;
                    }
                    Err(failure) => Err(failure),
                }
            }
            // The tool takes seconds to answer, other requests of the client go on meanwhile.
            Request::ReadUsage { account, fresh } => {
                let (accounts, tx) = (shared.accounts.clone(), tx.clone());
                tokio::spawn(async move {
                    let answer = accounts.usage(&AccountId(account), fresh).await.map(|usage| Response::Usage { usage: out(usage) });
                    let _ = tx.send(Frame::Reply { id, reply: answer.map_or_else(|f| Reply::Error(out(f)), Reply::Ok) }).await;
                });
                continue;
            }
            Request::LatestVersion { tool } => {
                let (setup, tx) = (shared.setup.clone(), tx.clone());
                tokio::spawn(async move {
                    let answer = setup.latest(translate::tool(tool)).await.map(|version| Response::Version { version });
                    let _ = tx.send(Frame::Reply { id, reply: answer.map_or_else(|f| Reply::Error(out(f)), Reply::Ok) }).await;
                });
                continue;
            }
            // All of them can wait for a long time. A client that leaves gives its request up.
            request @ (Request::StartJob { .. } | Request::WaitForJob { .. } | Request::StartHelper { .. } | Request::WaitForHelper { .. }) => {
                let (sessions, tx) = (shared.sessions.clone(), tx.clone());
                let gone = left.subscribe();
                tokio::spawn(async move {
                    let work = async {
                        let jobs = |job| Response::Jobs { jobs: vec![out(job)] };
                        let helpers = |helper| Response::Helpers { helpers: vec![out(helper)] };
                        match request {
                            Request::StartJob { key, command } => sessions.start_job(&key, command).await.map(jobs),
                            Request::WaitForJob { key, job } => sessions.wait_for_job(&key, &job).await.map(jobs),
                            Request::StartHelper { key, task, account } => sessions.start_helper(&key, task, account).await.map(helpers),
                            Request::WaitForHelper { key, helper } => sessions.wait_for_helper(&key, &helper).await.map(helpers),
                            _ => unreachable!("matched above"),
                        }
                    };
                    tokio::select! {
                        answer = work => {
                            let reply = answer.map_or_else(|f| Reply::Error(out(f)), Reply::Ok);
                            let _ = tx.send(Frame::Reply { id, reply }).await;
                        }
                        () = closed(gone) => {}
                    }
                });
                continue;
            }
            Request::Detach { session } => {
                watched.remove(&session).inspect(JoinHandle::abort);
                Ok(Response::Done)
            }
            Request::WatchDocuments { project } => match follow(&project, shared, tx.clone()).await {
                Ok(task) => {
                    folders.insert(project, task).inspect(JoinHandle::abort);
                    Ok(Response::Done)
                }
                Err(failure) => Err(failure),
            },
            Request::CloseProject { project } => {
                let answer = handle(Request::CloseProject { project: project.clone() }, shared).await;
                if answer.is_ok() {
                    folders.remove(&project).inspect(JoinHandle::abort);
                }
                answer
            }
            other => handle(other, shared).await,
        };
        let reply = answer.map_or_else(|f| Reply::Error(out(f)), Reply::Ok);
        if tx.send(Frame::Reply { id, reply }).await.is_err() {
            break;
        }
    }
    watched.values().chain(folders.values()).for_each(JoinHandle::abort);
    drop((tx, left));
    let _ = writer.await;
}

async fn closed(mut client: watch::Receiver<()>) {
    while client.changed().await.is_ok() {}
}

// Dropping the task ends the watch. Several changes in a short time become one event.
async fn follow(project: &str, shared: &Shared, tx: Sender<Frame>) -> Result<JoinHandle<()>, Failure> {
    let (changed, mut changes) = channel(1);
    let mut watch = shared.documents.watch(&ProjectId(project.into()), changed).await?;
    let (project, mut news) = (project.to_owned(), shared.news.follow());
    Ok(tokio::spawn(async move {
        loop {
            tokio::select! {
                changed = changes.recv() => if changed.is_none() { return },
                heard = news.recv() => {
                    let (about, what) = match heard {
                        Ok(news) => news,
                        Err(RecvError::Lagged(_)) => continue,
                        Err(RecvError::Closed) => return,
                    };
                    let project = project.clone();
                    let event = match what {
                        _ if about.0 != project => continue,
                        About::Sessions => client::Event::Sessions { project },
                        About::Decisions => client::Event::Decisions { project },
                    };
                    if tx.send(Frame::Event { event }).await.is_err() {
                        return;
                    }
                    continue;
                }
            }
            sleep(QUIET).await;
            let _ = changes.try_recv();
            let refreshed = tokio::task::spawn_blocking(move || {
                watch.refresh();
                watch
            });
            let Ok(same) = refreshed.await else { return };
            watch = same;
            if tx.send(Frame::Event { event: client::Event::Documents { project: project.clone() } }).await.is_err() {
                return;
            }
        }
    }))
}

// Only the kind is logged, a request can hold a private message.
fn kind(request: &Request) -> &'static str {
    match request {
        Request::Hello { .. } => "hello",
        Request::OpenProject { .. } => "open_project",
        Request::StartSession { .. } => "start_session",
        Request::Attach { .. } => "attach",
        Request::Send { .. } => "send",
        Request::Answer { .. } => "answer",
        Request::Stop { .. } => "stop",
        Request::Terminate { .. } => "terminate",
        Request::OpenDocument { .. } => "open_document",
        Request::SaveDocument { .. } => "save_document",
        _ => "other",
    }
}

// The timeline ends the receiver of a client that reads too slowly.
async fn forward(session: SessionId, mut events: tokio::sync::mpsc::Receiver<application::Event>, tx: Sender<Frame>) {
    while let Some(event) = events.recv().await {
        if tx.send(Frame::Event { event: client::Event::Session(out(event)) }).await.is_err() {
            return;
        }
    }
    let event = client::SessionEvent { session: session.0, seq: 0, change: client::Change::Lost };
    let _ = tx.send(Frame::Event { event: client::Event::Session(event) }).await;
}

async fn handle(request: Request, shared: &Shared) -> Result<Response, Failure> {
    let (workspace, sessions, accounts) = (&shared.workspace, &shared.sessions, &shared.accounts);
    let done = |()| Response::Done;
    match request {
        Request::RecentProjects => Ok(Response::Projects { projects: workspace.recent()?.into_iter().map(out).collect() }),
        Request::OpenProject { path } => workspace.open(&path).map(|(project, trusted)| Response::Project { project: out(project), trusted }),
        Request::TrustProject { project } => workspace.trust(&ProjectId(project)).map(done),
        // A project with a running task stays open, closing it must not end the work silently.
        Request::CloseProject { project } => {
            let project = ProjectId(project);
            if sessions.list(&project)?.iter().any(domain::Session::is_busy) {
                return Err(Failure::safe("project_busy", "a session of the project is working"));
            }
            workspace.close(&project);
            Ok(Response::Done)
        }
        Request::ListSessions { project } => Ok(Response::Sessions { sessions: sessions.list(&ProjectId(project))?.into_iter().map(out).collect() }),
        Request::ListActive => Ok(Response::Sessions { sessions: sessions.active().into_iter().map(out).collect() }),
        Request::StopAll => {
            sessions.stop_all().await;
            Ok(Response::Done)
        }
        Request::ListTools => Ok(Response::Tools { tools: sessions.tools().await.into_iter().map(out).collect() }),
        Request::ListAccounts => {
            let (added, found) = (accounts.list()?, accounts.found()?);
            Ok(Response::Accounts { accounts: added.into_iter().map(out).collect(), found: found.into_iter().map(out).collect() })
        }
        Request::AddAccount { tool, home, name } => accounts.add(translate::tool(tool), &home, &name).map(|_| Response::Done),
        Request::RenameAccount { account, name } => accounts.rename(&AccountId(account), &name).map(done),
        Request::RemoveAccount { account } => accounts.remove(&AccountId(account)).map(done),
        Request::ArrangeAccounts { accounts: order } => accounts.arrange(&order.into_iter().map(AccountId).collect::<Vec<_>>()).map(done),
        Request::StartSession { project, tool, account, approvals, kind, origin, first } => {
            let (tool, account) = (translate::tool(tool), account.map(AccountId));
            let new = NewSession { tool, account, approvals: translate::approvals(approvals), kind: translate::kind(kind), origin, first };
            sessions.start(&ProjectId(project), new).map(|s| Response::Session { session: out(s) })
        }
        Request::ListDocuments { project } => {
            Ok(Response::Documents { documents: shared.documents.list(&ProjectId(project)).await?.into_iter().map(out).collect() })
        }
        Request::OpenDocument { project, path } => shared.documents.open(&ProjectId(project), path).await.map(out),
        Request::SaveDocument { project, path, text, base } => {
            shared.documents.save(&ProjectId(project), path, text, base).await.map(|version| Response::Saved { version })
        }
        Request::SaveDraft { project, path, text, base } => shared.documents.save_draft(&ProjectId(project), path, Draft { text, base }).await.map(done),
        Request::DropDraft { project, path } => shared.documents.drop_draft(&ProjectId(project), path).await.map(done),
        Request::ReadBytes { project, path } => {
            shared.documents.bytes(&ProjectId(project), path).await.map(|bytes| Response::Bytes { data: STANDARD.encode(bytes) })
        }
        Request::ListSetup { project } => Ok(Response::Setup { accounts: shared.setup.list(&ProjectId(project)).await?.into_iter().map(out).collect() }),
        Request::OpenSetup { project, path } => shared.setup.open(&ProjectId(project), path).await.map(out),
        Request::SwitchSetup { project, account, name, path, on } => {
            shared.setup.switch(&ProjectId(project), AccountId(account), Wanted { name, path }, on).await.map(out)
        }
        Request::SaveSetup { project, path, text, base } => shared.setup.save(&ProjectId(project), path, text, base).await.map(done),
        Request::ListInstalls => {
            let installs = [Tool::Codex, Tool::Claude, Tool::Antigravity].map(|tool| out((tool, shared.setup.install(tool)))).into();
            Ok(Response::Installs { installs, runs: shared.setup.runs().into_iter().map(out).collect() })
        }
        Request::RunInstall { tool, command } => shared.setup.run(translate::tool(tool), &command).map(done),
        Request::StopInstall { run } => {
            shared.setup.stop(&run);
            Ok(Response::Done)
        }
        Request::GitStatus { project } => shared.git.status(&ProjectId(project)).await.map(|status| Response::GitStatus { status: status.map(out) }),
        Request::GitLog { project, skip } => {
            let commits = shared.git.log(&ProjectId(project), skip as usize).await?;
            Ok(Response::GitLog { commits: commits.into_iter().map(out).collect() })
        }
        Request::GitCommit { project, commit } => {
            let changes = shared.git.changes(&ProjectId(project), commit).await?;
            Ok(Response::GitChanges { changes: changes.into_iter().map(out).collect() })
        }
        Request::GitDiff { project, path, side } => {
            let patch = shared.git.diff(&ProjectId(project), path, translate::side(side)).await?;
            Ok(Response::GitDiff { patch: patch.text, cut: patch.cut })
        }
        Request::Send { session, text } => sessions.send(&SessionId(session), text).await.map(done),
        Request::Answer { session, entry, accept } => {
            let decision = if accept { Decision::Accepted } else { Decision::Declined };
            sessions.answer(&SessionId(session), EntryId(entry), decision).await.map(done)
        }
        Request::Stop { session } => sessions.stop(&SessionId(session)).await.map(done),
        Request::Terminate { session } => sessions.terminate(&SessionId(session)).await.map(done),
        Request::Retry { session } => sessions.retry(&SessionId(session)).await.map(done),
        Request::SetQuotaPolicy { session, policy } => sessions.set_policy(&SessionId(session), translate::policy(policy)).await.map(done),
        Request::StopJob { session, job } => {
            sessions.stop_job(&SessionId(session), &job);
            Ok(Response::Done)
        }
        Request::ListDecisions { project } => {
            Ok(Response::Decisions { decisions: shared.decisions.list(&ProjectId(project)).await?.into_iter().map(out).collect() })
        }
        Request::SettleDecision { project, decision, verdict } => {
            shared.decisions.settle(&ProjectId(project), RulingId(decision), translate::verdict(verdict)).await.map(done)
        }
        Request::ProposeDecision { key, title, wording, quote, document, reason, replaces } => {
            let said = sessions.said(&key, quote).await?;
            let proposal = Proposal { title, wording, document, reason, replaces: replaces.map(RulingId) };
            shared.decisions.propose(said, proposal).await.map(|_| Response::Done)
        }
        // An agent only follows what is in force.
        Request::ReadDecisions { key } => {
            let mut list = shared.decisions.list(&sessions.project_of(&key)?).await?;
            list.retain(|d| d.ruling.state == RulingState::Active);
            Ok(Response::Decisions { decisions: list.into_iter().map(out).collect() })
        }
        Request::HelperAccounts { key } => {
            Ok(Response::Accounts { accounts: sessions.helper_accounts(&key)?.into_iter().map(out).collect(), found: Vec::new() })
        }
        Request::ListHelpers { key } => Ok(Response::Helpers { helpers: sessions.helpers(&key).await?.into_iter().map(out).collect() }),
        Request::EndHelper { key, helper } => sessions.end_helper(&key, &helper).await.map(done),
        Request::ListJobs { key } => Ok(Response::Jobs { jobs: sessions.jobs(&key)?.into_iter().map(out).collect() }),
        Request::EndJob { key, job } => sessions.end_job(&key, &job).map(done),
        Request::HandOff { session, account } => sessions.hand_off(&SessionId(session), AccountId(account)).await.map(done),
        Request::End { session } => sessions.end(&SessionId(session)).await.map(done),
        Request::Hello { .. }
        | Request::Retire { .. }
        | Request::Attach { .. }
        | Request::Detach { .. }
        | Request::ReadUsage { .. }
        | Request::LatestVersion { .. }
        | Request::StartJob { .. }
        | Request::WaitForJob { .. }
        | Request::StartHelper { .. }
        | Request::WaitForHelper { .. }
        | Request::WatchDocuments { .. } => {
            unreachable!("handled by the caller")
        }
    }
}
