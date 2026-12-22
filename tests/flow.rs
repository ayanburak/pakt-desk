//! file: tests/flow.rs
//! importable: no
//!
//! Every test owns a temporary home, so nothing here reads or changes the setup of the user.
//!
//! description: Runs the real core process against a stand-in for Codex and checks what a client sees.

use client::*;
use std::fs::Permissions;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::process::{Child, Command};
use std::time::Duration;
use tempfile::TempDir;
use tokio::sync::mpsc::Receiver;
use tokio::time::{sleep, timeout};

const LIMIT: Duration = Duration::from_secs(20);

// --- Setup ---

fn start(project: impl Into<String>, approvals: ApprovalMode) -> Request {
    Request::StartSession { project: project.into(), approvals, kind: SessionKind::Lead, origin: None, first: None }
}

struct Home {
    folder: TempDir,
    core: Option<Child>,
}

// Ends the core even when a check fails before it. Its agent follows on its own.
impl Drop for Home {
    fn drop(&mut self) {
        self.kill();
    }
}

impl Home {
    fn new() -> Self {
        let folder = tempfile::tempdir().unwrap();
        for name in ["run", "project"] {
            std::fs::create_dir(folder.path().join(name)).unwrap();
        }
        Home { folder, core: None }
    }

    fn places(&self) -> Locations {
        let at = |name: &str| self.folder.path().join(name).join(APP_ID);
        Locations { data: at("data"), state: at("state"), runtime: at("run") }
    }

    fn command(&self) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_workspace-core"));
        let at = |name: &str| self.folder.path().join(name);
        command.env("HOME", self.folder.path()).env("XDG_DATA_HOME", at("data")).env("XDG_STATE_HOME", at("state")).env("XDG_RUNTIME_DIR", at("run"));
        command.env("WORKSPACE_CODEX", concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/codex_stand_in.py"));
        command
    }

    fn start(&mut self) {
        self.core = Some(self.command().spawn().unwrap());
    }

    fn kill(&mut self) {
        if let Some(mut core) = self.core.take() {
            let _ = core.kill();
            let _ = core.wait();
        }
    }

    async fn window(&self) -> Window {
        for _ in 0..200 {
            if let Ok((link, events)) = connect(&self.places()).await {
                return Window { link, events, seen: Vec::new(), state: SessionState::Starting, leftovers: Vec::new(), cursor: None };
            }
            sleep(Duration::from_millis(20)).await;
        }
        panic!("the core did not answer");
    }

    fn project(&self) -> PathBuf {
        self.folder.path().join("project")
    }

    // Opens and trusts the project and returns its ID.
    async fn open(&self, window: &Window) -> String {
        let Response::Project { project, .. } = window.ask(Request::OpenProject { path: self.project().display().to_string() }).await else { panic!() };
        window.ask(Request::TrustProject { project: project.id.clone() }).await;
        project.id
    }
}

// A client that applies events the way the interface does.
struct Window {
    link: Connection,
    events: Receiver<Event>,
    seen: Vec<Entry>,
    state: SessionState,
    leftovers: Vec<Leftover>,
    cursor: Option<Cursor>,
}

impl Window {
    async fn ask(&self, request: Request) -> Response {
        self.link.request(request).await.unwrap()
    }

    async fn begin(&mut self, project: &str, approvals: ApprovalMode) -> String {
        let Response::Session { session } = self.ask(start(project, approvals)).await else { panic!() };
        self.attach(project, &session.id, None).await;
        self.until("a ready session", |w| w.state == SessionState::Ready).await;
        session.id
    }

    async fn attach(&mut self, project: &str, session: &str, after: Option<Cursor>) -> bool {
        let request = Request::Attach { project: project.into(), session: session.into(), after };
        let Response::Attached { cursor, view, missed } = self.ask(request).await else { panic!() };
        let whole = view.is_some();
        if let Some(view) = view {
            (self.seen, self.state, self.leftovers) = (view.entries, view.state, view.leftovers);
            self.cursor = Some(cursor);
        }
        missed.into_iter().for_each(|e| self.apply(e));
        whole
    }

    // A gap or a repeated event fails the test at once.
    fn apply(&mut self, event: SessionEvent) {
        let cursor = self.cursor.as_mut().unwrap();
        assert_eq!(event.seq, cursor.seq + 1, "events must arrive once and in order");
        cursor.seq = event.seq;
        match event.change {
            Change::Entry { entry } => match self.seen.iter_mut().find(|e| e.id == entry.id) {
                Some(old) => *old = entry,
                None => self.seen.push(entry),
            },
            Change::Text { entry, text } => match &mut self.seen.iter_mut().find(|e| e.id == entry).unwrap().body {
                Body::Agent { text: old, .. } => old.get_or_insert_default().push_str(&text),
                Body::Command { output, .. } => output.push_str(&text),
                other => panic!("text for {other:?}"),
            },
            Change::State { state } => self.state = state,
            Change::Leftovers { leftovers } => self.leftovers = leftovers,
            Change::Tool { .. } => {}
            Change::Lost => panic!("the client was dropped"),
        }
    }

    async fn until(&mut self, what: &str, done: impl Fn(&Window) -> bool) {
        let wait = async {
            while !done(self) {
                let event = self.events.recv().await.expect("the core closed the connection");
                if let Event::Session(event) = event {
                    self.apply(event);
                }
            }
        };
        if timeout(LIMIT, wait).await.is_err() {
            panic!("waited too long for {what}, state {:?}, entries {:#?}", self.state, self.seen);
        }
    }

    async fn say(&mut self, session: &str, text: &str) {
        self.ask(Request::Send { session: session.into(), text: text.into() }).await;
    }

    async fn open(&self, project: &str, path: &str) -> (Option<DiskText>, Option<Draft>) {
        let Response::Document { disk, draft } = self.ask(Request::OpenDocument { project: project.into(), path: path.into() }).await else { panic!() };
        (disk, draft)
    }

    async fn documents(&self, project: &str) -> Vec<Document> {
        let Response::Documents { documents } = self.ask(Request::ListDocuments { project: project.into() }).await else { panic!() };
        documents
    }

    fn answers(&self) -> Vec<&str> {
        self.seen.iter().filter_map(|e| if let Body::Agent { text: Some(t), .. } = &e.body { Some(t.as_str()) } else { None }).collect()
    }

    fn delivery(&self) -> Option<Delivery> {
        self.seen.iter().rev().find_map(|e| if let Body::User { delivery, .. } = e.body { Some(delivery) } else { None })
    }

    fn command(&self) -> Option<(Progress, &str)> {
        self.seen.iter().rev().find_map(|e| if let Body::Command { progress, output, .. } = &e.body { Some((*progress, output.as_str())) } else { None })
    }

    fn noticed(&self, name: &str) -> bool {
        self.seen.iter().any(|e| matches!(&e.body, Body::Notice { code, .. } if code == name))
    }

    fn waiting(&self) -> Option<String> {
        self.seen.iter().find(|e| matches!(e.body, Body::Approval { decision: None, .. })).map(|e| e.id.clone())
    }
}

// Reads the process list directly, so the check does not depend on the code under test.
fn running(mark: &str) -> bool {
    let list = std::fs::read_dir("/proc").unwrap().flatten();
    list.filter_map(|d| std::fs::read(d.path().join("cmdline")).ok()).any(|line| String::from_utf8_lossy(&line).replace('\0', " ").trim_end() == mark)
}

// Every run waits for its own length, so a command from an earlier failed run is not mistaken.
fn nap(seconds: u32) -> String {
    format!("sleep {seconds}.{}", std::process::id())
}

// --- Conversation ---

#[tokio::test]
async fn an_agent_starts_only_in_a_trusted_project() {
    let mut home = Home::new();
    home.start();
    let mut window = home.window().await;
    let Response::Project { project, trusted } = window.ask(Request::OpenProject { path: home.project().display().to_string() }).await else { panic!() };
    assert!(!trusted);
    let start = start(project.id.clone(), ApprovalMode::ToolSettings);
    assert_eq!(window.link.request(start).await.unwrap_err().code, "project_not_trusted");
    window.ask(Request::TrustProject { project: project.id.clone() }).await;
    let session = window.begin(&project.id, ApprovalMode::ToolSettings).await;
    window.say(&session, "Merhaba dünya").await;
    window.until("the answer", |w| w.state == SessionState::Ready && !w.answers().is_empty()).await;
    assert_eq!(window.answers(), ["You said: Merhaba dünya"]);
    assert_eq!(window.delivery(), Some(Delivery::Delivered));
}

#[tokio::test]
async fn a_command_runs_only_after_approval() {
    let mut home = Home::new();
    home.start();
    let mut window = home.window().await;
    let project = home.open(&window).await;
    let session = window.begin(&project, ApprovalMode::AskFirst).await;
    for (accept, file, progress) in [(false, "declined", Progress::Declined), (true, "accepted", Progress::Completed)] {
        window.say(&session, &format!("run touch {file} && echo made")).await;
        window.until("the request", |w| w.state == SessionState::AwaitingApproval && w.waiting().is_some()).await;
        assert!(!home.project().join(file).exists());
        assert_eq!(window.command().unwrap().0, Progress::Waiting);
        let entry = window.waiting().unwrap();
        window.ask(Request::Answer { session: session.clone(), entry, accept }).await;
        window.until("the end", |w| w.state == SessionState::Ready).await;
        assert_eq!((home.project().join(file).exists(), window.command().unwrap().0), (accept, progress));
    }
    assert_eq!(window.command().unwrap().1, "made\n");
}

#[tokio::test]
async fn a_failed_turn_explains_itself_and_the_session_goes_on() {
    let mut home = Home::new();
    home.start();
    let mut window = home.window().await;
    let project = home.open(&window).await;
    let session = window.begin(&project, ApprovalMode::ToolSettings).await;
    window.say(&session, "quota").await;
    window.until("the notice", |w| w.noticed("quota_exhausted") && w.state == SessionState::Ready).await;
    window.say(&session, "die").await;
    window.until("the lost agent", |w| w.noticed("agent_closed") && w.state == SessionState::Interrupted).await;
    window.say(&session, "again").await;
    window.until("the answer", |w| w.state == SessionState::Ready).await;
    assert_eq!(window.answers(), ["You said: again"]);
}

// --- Stopping ---

#[tokio::test]
async fn a_command_left_behind_is_found_and_ended() {
    let nap = nap(31);
    let mut home = Home::new();
    home.start();
    let mut window = home.window().await;
    let project = home.open(&window).await;
    let session = window.begin(&project, ApprovalMode::ToolSettings).await;
    window.say(&session, &format!("run exec {nap}")).await;
    window.until("the command", |w| w.command().is_some()).await;
    while !running(&nap) {
        sleep(Duration::from_millis(20)).await;
    }
    window.ask(Request::Stop { session: session.clone() }).await;
    window.until("the leftover", |w| !w.leftovers.is_empty()).await;
    assert_eq!((window.state, window.command().unwrap().0), (SessionState::Interrupted, Progress::Unknown));
    assert_eq!(window.leftovers.iter().map(|l| l.command.as_str()).collect::<Vec<_>>(), [nap.as_str()]);
    // The next turn may begin before the user cares about the leftover.
    window.say(&session, "stream 150").await;
    window.until("the next turn", |w| w.answers().last().is_some_and(|a| a.contains("part 2 "))).await;
    window.ask(Request::Terminate { session: session.clone() }).await;
    window.until("the cleanup", |w| w.leftovers.is_empty()).await;
    assert_eq!((window.state, running(&nap)), (SessionState::Working, false));
}

#[tokio::test]
async fn stopping_closes_an_open_request() {
    let mut home = Home::new();
    home.start();
    let mut window = home.window().await;
    let project = home.open(&window).await;
    let session = window.begin(&project, ApprovalMode::AskFirst).await;
    window.say(&session, "run touch never").await;
    window.until("the request", |w| w.waiting().is_some()).await;
    let entry = window.waiting().unwrap();
    window.ask(Request::Stop { session: session.clone() }).await;
    window.until("the stop", |w| w.state == SessionState::Interrupted && w.waiting().is_none()).await;
    let late = window.link.request(Request::Answer { session, entry, accept: true }).await.unwrap_err();
    assert_eq!(late.code, "approval_closed");
    assert_eq!(window.command().unwrap().0, Progress::Declined);
    assert!(!home.project().join("never").exists());
}

// --- Closing and recovery ---

#[tokio::test]
async fn work_continues_without_a_window() {
    let mut home = Home::new();
    home.start();
    let mut window = home.window().await;
    let project = home.open(&window).await;
    let session = window.begin(&project, ApprovalMode::ToolSettings).await;
    window.say(&session, "stream 400").await;
    window.until("some text", |w| w.answers().iter().any(|a| a.contains("part 5 "))).await;
    // The answer takes eight seconds, which is longer than an idle core would wait.
    let Window { seen, state, leftovers, cursor, link, events } = window;
    drop((link, events));
    sleep(Duration::from_secs(6)).await;
    let mut window = Window { seen, state, leftovers, cursor: cursor.clone(), ..home.window().await };
    let Response::Project { trusted, .. } = window.ask(Request::OpenProject { path: home.project().display().to_string() }).await else { panic!() };
    assert!(trusted, "a project with running work stays open");
    assert!(!window.attach(&project, &session, cursor).await, "the missed events are enough");
    window.until("the end", |w| w.state == SessionState::Ready).await;
    assert_eq!(window.answers(), [(0..400).map(|n| format!("part {n} ")).collect::<String>()]);
}

#[tokio::test]
async fn a_killed_core_recovers_its_session() {
    let nap = nap(32);
    let mut home = Home::new();
    home.start();
    let mut window = home.window().await;
    let project = home.open(&window).await;
    let session = window.begin(&project, ApprovalMode::ToolSettings).await;
    window.say(&session, "run echo early").await;
    window.until("the first command", |w| w.state == SessionState::Ready && w.command().is_some()).await;
    window.say(&session, &format!("run exec {nap}")).await;
    window.until("the command", |w| w.command().is_some_and(|c| c.0 == Progress::Running) && w.delivery() == Some(Delivery::Delivered)).await;
    while !running(&nap) {
        sleep(Duration::from_millis(20)).await;
    }
    let before = window.cursor.clone();
    home.kill();
    home.start();
    let mut window = home.window().await;
    let project = home.open(&window).await;
    assert!(window.attach(&project, &session, before).await, "the old position belongs to the old core");
    window.until("the recovery", |w| !w.leftovers.is_empty() && w.answers().len() == 2).await;
    assert_eq!((window.state, window.command().unwrap().0), (SessionState::Interrupted, Progress::Unknown));
    assert_eq!(window.answers(), ["Running it."; 2], "the answers come back from the history of the tool");
    let first = window.seen.iter().find_map(|e| if let Body::Command { output, .. } = &e.body { Some(output.as_str()) } else { None });
    assert_eq!(first, Some("early\n"), "so does the output of a finished command");
    window.ask(Request::Terminate { session: session.clone() }).await;
    window.until("the cleanup", |w| w.leftovers.is_empty()).await;
    assert!(!running(&nap));
    window.say(&session, "continue").await;
    window.until("the answer", |w| w.state == SessionState::Ready).await;
    assert_eq!(window.answers().last(), Some(&"You said: continue"));
}

#[tokio::test]
async fn a_message_that_never_arrived_is_not_sent_again() {
    let mut home = Home::new();
    home.start();
    let mut window = home.window().await;
    let project = home.open(&window).await;
    let session = window.begin(&project, ApprovalMode::ToolSettings).await;
    window.say(&session, "silent").await;
    window.until("the stored message", |w| w.delivery() == Some(Delivery::Pending)).await;
    home.kill();
    home.start();
    let mut window = home.window().await;
    let project = home.open(&window).await;
    window.attach(&project, &session, None).await;
    window.until("the verdict", |w| w.delivery() == Some(Delivery::Failed)).await;
    assert!(window.answers().is_empty());
}

#[tokio::test]
async fn an_unused_core_leaves_and_only_one_runs() {
    let mut home = Home::new();
    // The web engine creates this folder first and leaves it open to others.
    std::fs::create_dir_all(home.places().data).unwrap();
    std::fs::set_permissions(home.places().data, Permissions::from_mode(0o755)).unwrap();
    home.start();
    let window = home.window().await;
    let mut second = home.command().spawn().unwrap();
    assert!(second.wait().unwrap().success(), "the second core gives up quietly");
    home.open(&window).await;
    drop(window);
    let mut core = home.core.take().unwrap();
    let left = timeout(LIMIT, async {
        while core.try_wait().unwrap().is_none() {
            sleep(Duration::from_millis(100)).await;
        }
    });
    let result = left.await;
    let _ = core.kill();
    assert!(result.is_ok(), "the core stayed without a client or a task");
    assert!(!home.places().socket().exists());
    assert_eq!(std::fs::metadata(home.places().data).unwrap().permissions().mode() & 0o777, 0o700);
    assert!(!home.places().data.join("application.db-wal").exists(), "the database is closed properly");
}

// --- Documents ---

#[tokio::test]
async fn unsaved_text_survives_a_killed_core() {
    let mut home = Home::new();
    std::fs::write(home.project().join("plan.md"), "# Plan\n").unwrap();
    home.start();
    let window = home.window().await;
    let project = home.open(&window).await;
    let version = window.open(&project, "plan.md").await.0.unwrap().version;
    let draft = Draft { text: "# Plan\n\nYarım cümle".into(), base: Some(version.clone()) };
    let Draft { text, base } = draft.clone();
    window.ask(Request::SaveDraft { project: project.clone(), path: "plan.md".into(), text, base }).await;
    home.kill();
    assert_eq!(std::fs::read_to_string(home.project().join("plan.md")).unwrap(), "# Plan\n", "a draft never touches the file");
    home.start();
    let window = home.window().await;
    let project = home.open(&window).await;
    assert_eq!(window.documents(&project).await, [Document { path: "plan.md".into(), draft: true }]);
    assert_eq!(window.open(&project, "plan.md").await.1, Some(draft.clone()));
    let save = Request::SaveDocument { project: project.clone(), path: "plan.md".into(), text: draft.text.clone(), base: Some(version) };
    window.ask(save.clone()).await;
    assert_eq!(std::fs::read_to_string(home.project().join("plan.md")).unwrap(), draft.text);
    assert_eq!(window.open(&project, "plan.md").await.1, None);
    assert_eq!(window.link.request(save).await.unwrap_err().code, "document_changed", "the old version cannot save twice");
}

#[tokio::test]
async fn a_change_by_the_agent_reaches_the_window() {
    let mut home = Home::new();
    std::fs::write(home.project().join("plan.md"), "one").unwrap();
    home.start();
    let mut window = home.window().await;
    let project = home.open(&window).await;
    window.ask(Request::WatchDocuments { project: project.clone() }).await;
    let session = window.begin(&project, ApprovalMode::ToolSettings).await;
    window.say(&session, "run printf two > plan.md && mkdir -p notes && printf new > notes/a.md").await;
    let news = async { while !matches!(window.events.recv().await, Some(Event::Documents { .. })) {} };
    timeout(LIMIT, news).await.expect("no event for the changed file");
    let seen = async {
        while window.documents(&project).await.len() < 2 {
            sleep(Duration::from_millis(50)).await;
        }
    };
    timeout(LIMIT, seen).await.unwrap();
    assert_eq!(window.open(&project, "plan.md").await.0.unwrap().text, "two");
}

#[tokio::test]
async fn a_side_question_stays_out_of_the_lead_conversation() {
    let mut home = Home::new();
    home.start();
    let mut window = home.window().await;
    let project = home.open(&window).await;
    let lead = window.begin(&project, ApprovalMode::ToolSettings).await;
    let mut aside = home.window().await;
    let request = Request::StartSession {
        project: project.clone(),
        approvals: ApprovalMode::ToolSettings,
        kind: SessionKind::Question,
        origin: Some("plan.md".into()),
        first: Some("folder".into()),
    };
    let Response::Session { session } = aside.ask(request).await else { panic!() };
    assert_eq!((session.kind, session.origin.as_deref(), session.title.as_str()), (SessionKind::Question, Some("plan.md"), "folder"));
    aside.attach(&project, &session.id, None).await;
    aside.until("the answer", |w| w.state == SessionState::Ready && !w.answers().is_empty()).await;
    let answer = aside.answers()[0].to_owned();
    assert_eq!(answer, format!("{} untrusted read-only", home.places().aside().display()));
    window.attach(&project, &lead, None).await;
    assert!(window.seen.is_empty());
}
