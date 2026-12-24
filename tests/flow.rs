//! file: tests/flow.rs
//! importable: no
//!
//! Every test owns a temporary home, so nothing here reads or changes the setup of the user.
//!
//! description: Runs the real core process against stand-ins for the AI tools and checks what a client sees.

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
    start_with(Tool::Codex, project, approvals)
}

fn start_with(tool: Tool, project: impl Into<String>, approvals: ApprovalMode) -> Request {
    Request::StartSession { project: project.into(), tool, account: None, approvals, kind: SessionKind::Lead, origin: None, first: None }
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
        let mut command = Command::new(env!("CARGO_BIN_EXE_desk-core"));
        let at = |name: &str| self.folder.path().join(name);
        command.env("HOME", self.folder.path()).env("XDG_DATA_HOME", at("data")).env("XDG_STATE_HOME", at("state")).env("XDG_RUNTIME_DIR", at("run"));
        command.env_remove("CLAUDE_CONFIG_DIR").env_remove("CODEX_HOME");
        for tool in ["codex", "claude", "antigravity"] {
            let program = format!("{}/../../tests/{tool}_stand_in.py", env!("CARGO_MANIFEST_DIR"));
            command.env(format!("DESK_{}", tool.to_uppercase()), program);
        }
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
                return Window { link, events, seen: Vec::new(), state: SessionState::Starting, leftovers: Vec::new(), fill: None, cursor: None };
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
    fill: Option<Fill>,
    cursor: Option<Cursor>,
}

impl Window {
    async fn ask(&self, request: Request) -> Response {
        self.link.request(request).await.unwrap()
    }

    async fn begin(&mut self, project: &str, approvals: ApprovalMode) -> String {
        self.begin_with(Tool::Codex, project, approvals).await
    }

    async fn begin_with(&mut self, tool: Tool, project: &str, approvals: ApprovalMode) -> String {
        let Response::Session { session } = self.ask(start_with(tool, project, approvals)).await else { panic!() };
        assert_eq!(session.tool, tool);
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
            Change::Filled { fill } => self.fill = Some(fill),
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

    // Waits for news that belongs to no session.
    async fn hear(&mut self, wanted: &Event) {
        let wait = async {
            loop {
                match self.events.recv().await.expect("the core closed the connection") {
                    Event::Session(event) => self.apply(event),
                    event if event == *wanted => return,
                    _ => {}
                }
            }
        };
        timeout(LIMIT, wait).await.expect("the news did not arrive");
    }

    async fn decisions(&self, project: &str) -> Vec<Ruling> {
        let Response::Decisions { decisions } = self.ask(Request::ListDecisions { project: project.into() }).await else { panic!() };
        decisions
    }

    async fn sessions(&self, project: &str) -> Vec<Session> {
        let Response::Sessions { sessions } = self.ask(Request::ListSessions { project: project.into() }).await else { panic!() };
        sessions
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
    window.until("the notice", |w| w.noticed("quota_exhausted") && w.state == SessionState::AwaitingQuota).await;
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
    let Window { seen, state, leftovers, cursor, link, events, .. } = window;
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
        tool: Tool::Codex,
        account: None,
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

// --- Other tools ---

// Both tools pass the same way as Codex: approval, stop, leftover and the return after a crash.
async fn a_tool_works_like_the_others(tool: Tool, seconds: u32) {
    let nap = nap(seconds);
    let mut home = Home::new();
    home.start();
    let mut window = home.window().await;
    let project = home.open(&window).await;
    let session = window.begin_with(tool, &project, ApprovalMode::AskFirst).await;
    window.say(&session, "Merhaba").await;
    window.until("the answer", |w| w.state == SessionState::Ready && !w.answers().is_empty()).await;
    assert_eq!((window.answers(), window.delivery()), (vec!["You said: Merhaba"], Some(Delivery::Delivered)));
    for (accept, file, progress) in [(false, "declined", Progress::Declined), (true, "accepted", Progress::Completed)] {
        window.say(&session, &format!("run touch {file} && echo made")).await;
        window.until("the request", |w| w.state == SessionState::AwaitingApproval && w.waiting().is_some()).await;
        assert!(!home.project().join(file).exists());
        let entry = window.waiting().unwrap();
        window.ask(Request::Answer { session: session.clone(), entry, accept }).await;
        window.until("the end", |w| w.state == SessionState::Ready).await;
        assert_eq!((home.project().join(file).exists(), window.command().unwrap().0), (accept, progress));
    }
    assert_eq!(window.command().unwrap().1, "made\n");
    window.say(&session, &format!("run exec {nap}")).await;
    window.until("the request", |w| w.waiting().is_some()).await;
    let entry = window.waiting().unwrap();
    window.ask(Request::Answer { session: session.clone(), entry, accept: true }).await;
    while !running(&nap) {
        sleep(Duration::from_millis(20)).await;
    }
    window.ask(Request::Stop { session: session.clone() }).await;
    window.until("the leftover", |w| !w.leftovers.is_empty()).await;
    assert_eq!(window.leftovers.iter().map(|l| l.command.as_str()).collect::<Vec<_>>(), [nap.as_str()]);
    window.ask(Request::Terminate { session: session.clone() }).await;
    window.until("the cleanup", |w| w.leftovers.is_empty()).await;
    let answers: Vec<String> = window.answers().into_iter().map(Into::into).collect();
    window.say(&session, "silent").await;
    window.until("the stored message", |w| w.delivery() == Some(Delivery::Pending)).await;

    home.kill();
    home.start();
    let mut window = home.window().await;
    let project = home.open(&window).await;
    window.attach(&project, &session, None).await;
    window.until("the history", |w| w.answers().len() == answers.len() && w.delivery() != Some(Delivery::Pending)).await;
    assert_eq!(window.answers(), answers, "the answers come back from the history of the tool");
    // Only a history that names its messages can prove that one never arrived.
    let verdict = if tool == Tool::Antigravity { Delivery::Unknown } else { Delivery::Failed };
    assert_eq!(window.delivery(), Some(verdict));
    window.say(&session, "continue").await;
    window.until("the answer", |w| w.state == SessionState::Ready && w.answers().len() > answers.len()).await;
    assert_eq!(window.answers().last(), Some(&"You said: continue"));
}

#[tokio::test]
async fn claude_code_works_like_codex() {
    a_tool_works_like_the_others(Tool::Claude, 33).await;
}

#[tokio::test]
async fn antigravity_works_like_codex() {
    a_tool_works_like_the_others(Tool::Antigravity, 34).await;
}

#[tokio::test]
async fn side_questions_of_every_tool_stay_in_their_own_folder() {
    let mut home = Home::new();
    home.start();
    let mut window = home.window().await;
    let project = home.open(&window).await;
    for (tool, limits) in [(Tool::Claude, "''"), (Tool::Antigravity, "True")] {
        let (kind, first) = (SessionKind::Question, Some("tools".into()));
        let request = Request::StartSession { project: project.clone(), tool, account: None, approvals: ApprovalMode::AskFirst, kind, origin: None, first };
        let Response::Session { session } = window.ask(request).await else { panic!() };
        window.attach(&project, &session.id, None).await;
        window.until("the answer", |w| w.state == SessionState::Ready && !w.answers().is_empty()).await;
        assert_eq!(window.answers(), [format!("{} {limits}", home.places().aside().display())]);
    }
}

#[tokio::test]
async fn a_missing_tool_is_shown_openly() {
    let mut home = Home::new();
    home.core = Some(home.command().env("DESK_CODEX", "/nowhere/codex").spawn().unwrap());
    let window = home.window().await;
    let Response::Tools { tools } = window.ask(Request::ListTools).await else { panic!() };
    let versions: Vec<_> = tools.iter().map(|t| (t.tool, t.version.as_deref())).collect();
    assert_eq!(versions, [(Tool::Codex, None), (Tool::Claude, Some("2.1.356")), (Tool::Antigravity, Some("1.6.2"))]);
}

// --- Accounts ---

#[tokio::test]
async fn each_account_keeps_its_own_conversations_and_limits() {
    let mut home = Home::new();
    for path in [".codex", ".codex-2", ".claude-2/projects"] {
        std::fs::create_dir_all(home.folder.path().join(path)).unwrap();
    }
    for path in [".codex/auth.json", ".codex-2/auth.json"] {
        std::fs::write(home.folder.path().join(path), "").unwrap();
    }
    home.start();
    let mut window = home.window().await;
    let Response::Accounts { accounts, found } = window.ask(Request::ListAccounts).await else { panic!() };
    assert_eq!((accounts.len(), found.len()), (0, 3), "nothing is added without the user");
    for setup in found {
        let name = setup.home.rsplit('/').next().unwrap().to_owned();
        window.ask(Request::AddAccount { tool: setup.tool, home: setup.home, name }).await;
    }
    let Response::Accounts { accounts, found } = window.ask(Request::ListAccounts).await else { panic!() };
    assert_eq!(accounts.iter().map(|a| a.name.as_str()).collect::<Vec<_>>(), [".codex", ".codex-2", ".claude-2"]);
    assert!(found.is_empty());
    for (account, used) in accounts.iter().zip([40, 40, 12]) {
        let Response::Usage { usage } = window.ask(Request::ReadUsage { account: account.id.clone(), fresh: false }).await else { panic!() };
        assert_eq!((usage.plan.as_deref(), usage.windows), (Some(account.name.as_str()), vec![UsageWindow { minutes: 300, used, resets: Some(4102444800) }]));
    }

    let project = home.open(&window).await;
    let second = &accounts[1];
    let start = |tool| Request::StartSession {
        project: project.clone(),
        tool,
        account: Some(second.id.clone()),
        approvals: ApprovalMode::ToolSettings,
        kind: SessionKind::Lead,
        origin: None,
        first: Some("account".into()),
    };
    assert_eq!(window.link.request(start(Tool::Claude)).await.unwrap_err().code, "account_unknown");
    let Response::Session { session } = window.ask(start(Tool::Codex)).await else { panic!() };
    window.attach(&project, &session.id, None).await;
    window.until("the answer", |w| w.state == SessionState::Ready && !w.answers().is_empty()).await;
    assert_eq!(window.answers(), [".codex-2"]);

    // A removed account is no longer offered, its conversation still opens.
    window.ask(Request::RemoveAccount { account: second.id.clone() }).await;
    home.kill();
    home.start();
    let mut window = home.window().await;
    let Response::Accounts { accounts, found } = window.ask(Request::ListAccounts).await else { panic!() };
    assert_eq!((accounts.len(), found.len()), (2, 1));
    let project = home.open(&window).await;
    window.attach(&project, &session.id, None).await;
    window.until("the history", |w| !w.answers().is_empty()).await;
    assert_eq!(window.answers(), [".codex-2"]);
}

// --- Continuity ---

// Returns the IDs of the added accounts in their order.
async fn with_accounts(home: &Home, window: &Window, names: &[(Tool, &str)]) -> Vec<String> {
    for (tool, name) in names {
        let folder = home.folder.path().join(name);
        std::fs::create_dir_all(&folder).unwrap();
        window.ask(Request::AddAccount { tool: *tool, home: folder.display().to_string(), name: (*name).into() }).await;
    }
    let Response::Accounts { accounts, .. } = window.ask(Request::ListAccounts).await else { panic!() };
    accounts.into_iter().map(|a| a.id).collect()
}

async fn begin_on(window: &mut Window, project: &str, account: &str, approvals: ApprovalMode) -> String {
    let (project, account, kind) = (project.to_owned(), Some(account.to_owned()), SessionKind::Lead);
    let request = Request::StartSession { project: project.clone(), tool: Tool::Codex, account, approvals, kind, origin: None, first: None };
    let Response::Session { session } = window.ask(request).await else { panic!() };
    window.attach(&project, &session.id, None).await;
    window.until("a ready session", |w| w.state == SessionState::Ready).await;
    session.id
}

fn handoff(window: &Window) -> Option<(String, String, Progress, String)> {
    window.seen.iter().rev().find_map(|e| match &e.body {
        Body::Handoff { from, to, progress, detail } => Some((from.clone(), to.clone(), *progress, detail.clone())),
        _ => None,
    })
}

#[tokio::test]
async fn a_waiting_session_goes_on_after_the_limit_without_a_window() {
    let mut home = Home::new();
    home.start();
    let mut window = home.window().await;
    let accounts = with_accounts(&home, &window, &[(Tool::Codex, ".codex")]).await;
    let project = home.open(&window).await;
    let session = begin_on(&mut window, &project, &accounts[0], ApprovalMode::ToolSettings).await;
    window.say(&session, "quota 9").await;
    window.until("the limit", |w| w.state == SessionState::AwaitingQuota).await;
    let Response::Sessions { sessions } = window.ask(Request::ListActive).await else { panic!() };
    assert!(sessions.is_empty(), "nothing goes on before the user decides");
    window.ask(Request::SetQuotaPolicy { session: session.clone(), policy: QuotaPolicy::Wait }).await;
    let Response::Sessions { sessions } = window.ask(Request::ListActive).await else { panic!() };
    assert_eq!(sessions.len(), 1, "a waiting session keeps the core alive");
    drop(window);
    // Longer than an idle core would stay and shorter than the limit.
    sleep(Duration::from_secs(7)).await;
    let mut window = home.window().await;
    let project = home.open(&window).await;
    window.attach(&project, &session, None).await;
    window.until("the end", |w| w.state == SessionState::Ready && !w.answers().is_empty()).await;
    assert!(window.answers()[0].starts_with("You said: The usage limit interrupted") && window.answers()[0].ends_with("quota 9"));
    assert!(window.noticed("quota_renewed"));
}

#[tokio::test]
async fn the_next_free_account_checks_the_task_and_takes_over() {
    let mut home = Home::new();
    home.start();
    let mut window = home.window().await;
    let names = [(Tool::Codex, ".codex"), (Tool::Codex, ".codex-2"), (Tool::Antigravity, ".gemini"), (Tool::Codex, ".codex-3")];
    let accounts = with_accounts(&home, &window, &names).await;
    std::fs::write(home.folder.path().join(".codex-2/limit"), "4102444800").unwrap();
    let project = home.open(&window).await;
    let session = begin_on(&mut window, &project, &accounts[0], ApprovalMode::ToolSettings).await;
    window.say(&session, "hello").await;
    window.until("the answer", |w| w.state == SessionState::Ready && !w.answers().is_empty()).await;
    let policy = QuotaPolicy::HandOff { order: AccountOrder::Listed, other_tools: true };
    window.ask(Request::SetQuotaPolicy { session: session.clone(), policy }).await;
    window.say(&session, "quota 60").await;
    window.until("the handoff", |w| w.state == SessionState::Ready && w.answers().len() == 2).await;
    let passed = (".codex".to_owned(), ".codex-3".to_owned(), Progress::Completed, "never read-only".to_owned());
    assert_eq!(handoff(&window), Some(passed), "a full account and one without limits are left out");
    assert!(window.answers()[1].starts_with("You said: You now have control"));
    window.say(&session, "account").await;
    window.until("the answer", |w| w.state == SessionState::Ready && w.answers().len() == 3).await;
    assert_eq!(window.answers()[2], ".codex-3");
    window.say(&session, "folder").await;
    window.until("the answer", |w| w.state == SessionState::Ready && w.answers().len() == 4).await;
    assert!(window.answers()[3].ends_with("None None"), "the limits of the check end with it: {}", window.answers()[3]);
    let before: Vec<String> = window.answers().into_iter().map(Into::into).collect();

    home.kill();
    home.start();
    let mut window = home.window().await;
    let project = home.open(&window).await;
    window.attach(&project, &session, None).await;
    window.until("the history", |w| w.answers().len() == 4).await;
    sleep(Duration::from_millis(300)).await;
    assert_eq!(window.answers(), before, "both accounts give their part and the check stays hidden");
}

#[tokio::test]
async fn a_blocked_check_leaves_the_task_where_it_was() {
    let mut home = Home::new();
    home.start();
    let mut window = home.window().await;
    let accounts = with_accounts(&home, &window, &[(Tool::Codex, ".codex"), (Tool::Codex, ".codex-2"), (Tool::Antigravity, ".gemini")]).await;
    let project = home.open(&window).await;
    let session = begin_on(&mut window, &project, &accounts[0], ApprovalMode::ToolSettings).await;
    let same = Request::HandOff { session: session.clone(), account: accounts[0].clone() };
    assert_eq!(window.link.request(same).await.unwrap_err().code, "handoff_same_account");
    for (account, code) in [(1, "handoff_blocked"), (2, "handoff_unsupported")] {
        std::fs::write(home.project().join("blocked"), "").unwrap();
        window.ask(Request::HandOff { session: session.clone(), account: accounts[account].clone() }).await;
        window.until("the refusal", |w| w.state == SessionState::Ready && w.noticed(code)).await;
        assert_eq!(handoff(&window).unwrap().2, Progress::Failed);
    }
    window.say(&session, "account").await;
    window.until("the answer", |w| w.state == SessionState::Ready && !w.answers().is_empty()).await;
    assert_eq!(window.answers(), [".codex"]);
}

#[tokio::test]
async fn a_running_command_survives_a_handoff_to_another_tool() {
    let nap = nap(35);
    let mut home = Home::new();
    home.start();
    let mut window = home.window().await;
    let accounts = with_accounts(&home, &window, &[(Tool::Codex, ".codex"), (Tool::Claude, ".claude")]).await;
    let project = home.open(&window).await;
    let session = begin_on(&mut window, &project, &accounts[0], ApprovalMode::ToolSettings).await;
    window.say(&session, &format!("run exec {nap}")).await;
    while !running(&nap) {
        sleep(Duration::from_millis(20)).await;
    }
    window.ask(Request::Stop { session: session.clone() }).await;
    window.until("the leftover", |w| !w.leftovers.is_empty()).await;
    window.ask(Request::HandOff { session: session.clone(), account: accounts[1].clone() }).await;
    window.until("the handoff", |w| w.state == SessionState::Ready && w.answers().iter().any(|a| a.contains("You now have control"))).await;
    assert_eq!(handoff(&window).unwrap().3, "Read,Glob,Grep");
    assert!(running(&nap));
    sleep(Duration::from_millis(500)).await;
    window.say(&session, "hello").await;
    window.until("the answer", |w| w.state == SessionState::Ready && w.answers().last() == Some(&"You said: hello")).await;
    assert_eq!(window.leftovers.iter().map(|l| l.command.as_str()).collect::<Vec<_>>(), [nap.as_str()], "only the command is listed");
    window.ask(Request::Terminate { session }).await;
    window.until("the cleanup", |w| w.leftovers.is_empty()).await;
    assert!(!running(&nap));
}

fn job(window: &Window) -> Option<(String, Progress, String)> {
    window.seen.iter().rev().find_map(|e| match &e.body {
        Body::Command { progress, output, .. } => Some((e.job.clone()?, *progress, output.clone())),
        _ => None,
    })
}

async fn decide(window: &mut Window, session: &str, accept: bool) {
    window.until("the request", |w| w.state == SessionState::AwaitingApproval && w.waiting().is_some()).await;
    let entry = window.waiting().unwrap();
    window.ask(Request::Answer { session: session.into(), entry, accept }).await;
}

#[tokio::test]
async fn a_job_starts_only_after_approval_and_can_be_stopped() {
    let nap = nap(36);
    let mut home = Home::new();
    home.start();
    let mut window = home.window().await;
    let project = home.open(&window).await;
    let session = window.begin(&project, ApprovalMode::ToolSettings).await;
    window.say(&session, "tool start_job touch declined").await;
    decide(&mut window, &session, false).await;
    window.until("the end", |w| w.state == SessionState::Ready).await;
    assert!(window.answers()[0].starts_with("job_declined") && !home.project().join("declined").exists());
    assert_eq!(job(&window).unwrap().1, Progress::Declined);

    window.say(&session, "tool start_job echo made; exit 3").await;
    decide(&mut window, &session, true).await;
    window.until("the job", |w| w.state == SessionState::Ready && job(w).is_some_and(|j| j.1 == Progress::Failed)).await;
    let (id, _, output) = job(&window).unwrap();
    assert_eq!(output, "made\n");
    window.say(&session, &format!("tool wait_for_job {id}")).await;
    window.until("the answer", |w| w.state == SessionState::Ready && w.answers().len() == 3).await;
    assert!(window.answers()[2].contains(r#""state":"finished","exit_code":3"#), "{}", window.answers()[2]);

    // The background command shows that everything in the group ends.
    window.say(&session, &format!("tool start_job {nap} & wait")).await;
    decide(&mut window, &session, true).await;
    window.until("the end", |w| w.state == SessionState::Ready && job(w).is_some_and(|j| j.1 == Progress::Running)).await;
    while !running(&nap) {
        sleep(Duration::from_millis(20)).await;
    }
    window.ask(Request::StopJob { session, job: job(&window).unwrap().0 }).await;
    window.until("the stop", |w| job(w).is_some_and(|j| j.1 == Progress::Failed)).await;
    assert!(!running(&nap));
}

#[tokio::test]
async fn a_job_survives_a_handoff_and_the_end_of_the_core() {
    let mut home = Home::new();
    home.start();
    let mut window = home.window().await;
    let accounts = with_accounts(&home, &window, &[(Tool::Codex, ".codex"), (Tool::Codex, ".codex-2")]).await;
    let project = home.open(&window).await;
    let session = begin_on(&mut window, &project, &accounts[0], ApprovalMode::ToolSettings).await;
    window.say(&session, "tool start_job echo run >> starts; while [ ! -e go ]; do sleep 0.05; done; echo end").await;
    decide(&mut window, &session, true).await;
    window.until("the end", |w| w.state == SessionState::Ready).await;
    let Response::Sessions { sessions } = window.ask(Request::ListActive).await else { panic!() };
    assert_eq!(sessions.len(), 1, "closing the window has to mention the job");
    window.ask(Request::HandOff { session: session.clone(), account: accounts[1].clone() }).await;
    window.until("the handoff", |w| w.state == SessionState::Ready && handoff(w).is_some_and(|h| h.2 == Progress::Completed)).await;
    let found = handoff(&window).unwrap().3;
    assert!(found.contains(r#""state":"running""#) && found.contains("job_not_allowed"), "{found}");
    assert!(window.leftovers.is_empty(), "a job is no leftover command");
    assert_eq!(job(&window).unwrap().1, Progress::Running);

    home.kill();
    home.start();
    let mut window = home.window().await;
    let project = home.open(&window).await;
    window.attach(&project, &session, None).await;
    window.until("the running job", |w| job(w).is_some_and(|j| j.1 == Progress::Running)).await;
    std::fs::write(home.project().join("go"), "").unwrap();
    window.until("the end of the job", |w| job(w).is_some_and(|j| j.1 == Progress::Completed && j.2 == "end\n")).await;
    assert_eq!(std::fs::read_to_string(home.project().join("starts")).unwrap(), "run\n");
}

// --- Decisions and helpers ---

// Lets the agent call a tool with several fields and returns what it was told.
async fn call(home: &Home, window: &mut Window, session: &str, name: &str, fields: &str) -> String {
    std::fs::write(home.project().join("fields.json"), fields).unwrap();
    let before = window.answers().len();
    window.say(session, &format!("tool {name} @fields.json")).await;
    window.until("the answer", |w| w.state == SessionState::Ready && w.answers().len() > before).await;
    window.answers().last().unwrap().to_string()
}

#[tokio::test]
async fn a_decision_counts_only_with_the_words_and_the_approval_of_the_user() {
    let mut home = Home::new();
    home.start();
    let mut window = home.window().await;
    let project = home.open(&window).await;
    let session = window.begin(&project, ApprovalMode::ToolSettings).await;
    window.ask(Request::WatchDocuments { project: project.clone() }).await;
    window.say(&session, "Use four spaces, please.").await;
    window.until("the answer", |w| w.state == SessionState::Ready && w.answers().len() == 1).await;
    let propose = |quote: &str, wording: &str, replaces: &str| {
        format!(r#"{{"title":"Indent","wording":"{wording}","quote":"{quote}","document":"rules.md","replaces":"{replaces}"}}"#)
    };
    let refused = call(&home, &mut window, &session, "propose_decision", &propose("Use tabs", "Tabs.", "")).await;
    assert!(refused.starts_with("decision_not_said"), "{refused}");
    // The words of the agent are no decision of the user.
    let refused = call(&home, &mut window, &session, "propose_decision", &propose("You said: Use four", "Four.", "")).await;
    assert!(refused.starts_with("decision_not_said"), "{refused}");
    assert!(window.decisions(&project).await.is_empty());

    call(&home, &mut window, &session, "propose_decision", &propose("four spaces", "Four spaces.", "")).await;
    let [open] = &window.decisions(&project).await[..] else { panic!() };
    assert_eq!((open.state, open.response.as_str()), (RulingState::Proposed, "Use four spaces, please."));
    assert!(!home.project().join("rules.md").exists());
    assert_eq!(call(&home, &mut window, &session, "list_decisions", "{}").await, "[]");

    let approve = |wording: &str| Verdict::Approve { title: "Indent".into(), wording: wording.into(), document: "rules.md".into() };
    let settle = |decision: &str, verdict| Request::SettleDecision { project: project.clone(), decision: decision.into(), verdict };
    window.ask(settle(&open.id, approve("Exactly four spaces."))).await;
    window.hear(&Event::Decisions { project: project.clone() }).await;
    let file = home.project().join("rules.md");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "## Indent\n\nExactly four spaces.\n");
    assert_eq!(window.link.request(settle(&open.id, Verdict::Reject)).await.unwrap_err().code, "decision_settled");
    assert!(call(&home, &mut window, &session, "list_decisions", "{}").await.contains("Exactly four spaces."));

    call(&home, &mut window, &session, "propose_decision", &propose("four spaces", "Two spaces.", &open.id)).await;
    let newer = window.decisions(&project).await[0].clone();
    std::fs::write(&file, "# Rules\n\n## Indent\n\nThree spaces.\n").unwrap();
    assert!(!window.decisions(&project).await[1].intact, "a change outside has to show");
    assert_eq!(window.link.request(settle(&newer.id, approve("Two spaces."))).await.unwrap_err().code, "decision_text_changed");
    std::fs::write(&file, "# Rules\n\n## Indent\n\nExactly four spaces.\n\n## Names\n\nShort.\n").unwrap();
    window.ask(settle(&newer.id, approve("Two spaces."))).await;
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "# Rules\n\n## Indent\n\nTwo spaces.\n\n## Names\n\nShort.\n");
    let states: Vec<_> = window.decisions(&project).await.iter().map(|d| (d.state, d.intact)).collect();
    assert_eq!(states, [(RulingState::Active, true), (RulingState::Superseded, true)]);

    home.kill();
    home.start();
    let window = home.window().await;
    let project = home.open(&window).await;
    assert_eq!(window.decisions(&project).await.len(), 2);
}

fn helper(window: &Window) -> Option<(String, String, Progress)> {
    window.seen.iter().rev().find_map(|e| match &e.body {
        Body::Helper { session, account, progress, .. } => Some((session.clone(), account.clone(), *progress)),
        _ => None,
    })
}

#[tokio::test]
async fn a_helper_starts_only_after_approval_and_returns_a_summary() {
    let mut home = Home::new();
    home.start();
    let mut window = home.window().await;
    let accounts = with_accounts(&home, &window, &[(Tool::Codex, ".codex"), (Tool::Claude, ".claude")]).await;
    let project = home.open(&window).await;
    let session = begin_on(&mut window, &project, &accounts[0], ApprovalMode::ToolSettings).await;
    window.ask(Request::WatchDocuments { project: project.clone() }).await;
    let names = call(&home, &mut window, &session, "list_accounts", "{}").await;
    assert!(names.contains(r#""tool":"claude""#) && !names.contains(home.folder.path().to_str().unwrap()), "{names}");

    std::fs::write(home.project().join("fields.json"), r#"{"task":"Read the notes","account":".claude"}"#).unwrap();
    window.say(&session, "tool start_helper @fields.json").await;
    decide(&mut window, &session, false).await;
    window.until("the end", |w| w.state == SessionState::Ready).await;
    assert!(window.answers().last().unwrap().starts_with("helper_declined"));
    assert_eq!(window.sessions(&project).await.len(), 1);

    window.say(&session, "tool start_helper @fields.json").await;
    decide(&mut window, &session, true).await;
    window.hear(&Event::Sessions { project: project.clone() }).await;
    window.until("the helper", |w| w.state == SessionState::Ready && helper(w).is_some_and(|h| h.2 == Progress::Completed)).await;
    let (id, account, _) = helper(&window).unwrap();
    assert_eq!(account, ".claude");
    let sessions = window.sessions(&project).await;
    let own = sessions.iter().find(|s| s.id == id).unwrap();
    assert_eq!((own.kind, own.tool, own.parent.as_deref()), (SessionKind::Helper, Tool::Claude, Some(session.as_str())));
    assert_eq!(own.title, "Read the notes");
    window.say(&session, &format!("tool wait_for_helper {id}")).await;
    window.until("the summary", |w| w.state == SessionState::Ready && w.answers().last().is_some_and(|a| a.contains("## Your part"))).await;
    assert_eq!(window.fill.map(|f| f.size), Some(10000));

    // A helper on the same tool shows what it may do and how the lead ends it.
    let next = home.project().join("fields.json");
    std::fs::write(&next, r#"{"task":"Look around"}"#).unwrap();
    window.say(&session, "tool start_helper @fields.json").await;
    decide(&mut window, &session, true).await;
    window.until("the second helper", |w| w.state == SessionState::Ready && helper(w).is_some_and(|h| h.0 != id && h.2 == Progress::Completed)).await;
    let (second, account, _) = helper(&window).unwrap();
    assert_eq!(account, ".codex", "without a name the account of the lead is used");
    let mut aside = home.window().await;
    aside.attach(&project, &second, None).await;
    aside.until("a ready helper", |w| w.state == SessionState::Ready).await;
    for name in ["start_helper", "propose_decision"] {
        std::fs::write(&next, r#"{"task":"More","title":"a","wording":"b","quote":"tool","document":"c.md"}"#).unwrap();
        let before = aside.answers().len();
        aside.say(&second, &format!("tool {name} @fields.json")).await;
        aside.until("the refusal", |w| w.state == SessionState::Ready && w.answers().len() > before).await;
        assert!(aside.answers().last().unwrap().starts_with("helper_not_allowed"));
    }
    aside.say(&second, "stream 1000").await;
    aside.until("some work", |w| w.answers().last().is_some_and(|a| a.contains("part 3 "))).await;
    window.say(&session, &format!("tool stop_helper {second}")).await;
    aside.until("the stop", |w| w.state == SessionState::Interrupted).await;
    window.until("the end", |w| w.state == SessionState::Ready).await;

    let own_way = Request::StartSession {
        project,
        tool: Tool::Codex,
        account: None,
        approvals: ApprovalMode::ToolSettings,
        kind: SessionKind::Helper,
        origin: None,
        first: None,
    };
    assert_eq!(window.link.request(own_way).await.unwrap_err().code, "helper_not_allowed");
}

// --- Leaving for a newer version ---

#[tokio::test]
async fn an_older_core_finishes_its_work_and_leaves() {
    let mut home = Home::new();
    home.start();
    let mut window = home.window().await;
    let project = home.open(&window).await;
    let session = window.begin(&project, ApprovalMode::ToolSettings).await;
    window.say(&session, "stream 50").await;
    window.until("some text", |w| !w.answers().is_empty()).await;
    let Response::Sessions { sessions } = window.ask(Request::ListActive).await else { panic!() };
    assert_eq!(sessions.iter().map(|s| s.id.as_str()).collect::<Vec<_>>(), [session.as_str()]);
    let places = home.places();
    let gone = tokio::spawn(async move { retire(&places, false).await });
    window.until("the end of the work", |w| w.state == SessionState::Ready).await;
    timeout(LIMIT, gone).await.expect("the core stayed").unwrap().unwrap();
    assert!(!home.places().socket().exists());
}

#[tokio::test]
async fn work_that_nobody_can_answer_is_stopped_on_request() {
    let mut home = Home::new();
    home.start();
    let mut window = home.window().await;
    let project = home.open(&window).await;
    let session = window.begin(&project, ApprovalMode::AskFirst).await;
    window.say(&session, "run touch never").await;
    window.until("the request", |w| w.waiting().is_some()).await;
    timeout(LIMIT, retire(&home.places(), true)).await.expect("the core stayed").unwrap();
    assert!(!home.project().join("never").exists());
}

// --- Repository ---

#[tokio::test]
async fn a_repository_is_shown_only_in_a_trusted_project() {
    let mut home = Home::new();
    let folder = home.project();
    let git = |arguments: &[&str]| {
        let mut command = Command::new("git");
        command.args(["-c", "user.name=Test", "-c", "user.email=test@example.com"]).args(arguments).current_dir(&folder);
        assert!(command.env("GIT_CONFIG_GLOBAL", "/dev/null").output().unwrap().status.success());
    };
    std::fs::write(home.project().join("plan.md"), "bir\n").unwrap();
    git(&["init", "-q", "-b", "main"]);
    git(&["add", "."]);
    git(&["commit", "-qm", "First"]);
    std::fs::write(home.project().join("plan.md"), "iki\n").unwrap();
    home.start();
    let mut window = home.window().await;
    let Response::Project { project, .. } = window.ask(Request::OpenProject { path: home.project().display().to_string() }).await else { panic!() };
    let status = Request::GitStatus { project: project.id.clone() };
    assert_eq!(window.link.request(status.clone()).await.unwrap_err().code, "project_not_trusted");
    let project = home.open(&window).await;
    let Response::GitStatus { status: Some(seen) } = window.ask(status).await else { panic!() };
    assert_eq!(seen.changes, [FileChange { path: "plan.md".into(), kind: ChangeKind::Modified, staged: false }]);
    let Response::GitDiff { patch, .. } = window.ask(Request::GitDiff { project: project.clone(), path: "plan.md".into(), side: Side::Unstaged }).await else {
        panic!()
    };
    assert!(patch.contains("-bir\n+iki"));
    window.ask(Request::WatchDocuments { project: project.clone() }).await;
    git(&["commit", "-qam", "Second"]);
    let news = async { while !matches!(window.events.recv().await, Some(Event::Documents { .. })) {} };
    timeout(LIMIT, news).await.expect("no event for the commit");
    let Response::GitLog { commits } = window.ask(Request::GitLog { project, skip: 0 }).await else { panic!() };
    assert_eq!(commits.iter().map(|c| c.subject.as_str()).collect::<Vec<_>>(), ["Second", "First"]);
}

// --- Setup of the tools ---

impl Home {
    fn put(&self, path: &str, text: &str) -> String {
        let path = self.folder.path().canonicalize().unwrap().join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, text).unwrap();
        path.display().to_string()
    }
}

#[tokio::test]
async fn a_shared_setting_names_its_accounts_and_can_be_taken_back() {
    let mut home = Home::new();
    let shared = home.put("ai/settings.json", "{\n  \"env\": {\n    \"API_TOKEN\": \"very-private\"\n  }\n}\n");
    let other = home.put("ai/other.md", "not in use");
    home.put("project/CLAUDE.md", "Rules");
    for account in [".claude", ".claude-2"] {
        home.put(&format!("{account}/projects/x"), "");
        home.put(&format!("{account}/skills/plan/SKILL.md"), "---\nname: plan\n---\n");
        std::os::unix::fs::symlink(&shared, home.folder.path().join(account).join("settings.json")).unwrap();
    }
    home.start();
    let window = home.window().await;
    let project = home.open(&window).await;
    for account in [".claude", ".claude-2"] {
        let place = home.folder.path().join(account).display().to_string();
        window.ask(Request::AddAccount { tool: Tool::Claude, home: place, name: account.into() }).await;
    }
    let list = async || {
        let Response::Setup { accounts } = window.ask(Request::ListSetup { project: project.clone() }).await else { panic!() };
        accounts
    };
    let accounts = list().await;
    let skill = accounts[0].resources.iter().find(|r| r.name == "plan").unwrap().clone();
    assert!(skill.switch && skill.state == ResourceState::On);
    assert!(accounts[1].resources.iter().any(|r| r.name == "CLAUDE.md" && r.scope == Scope::Project));

    let account = accounts[0].account.id.clone();
    let switch = Request::SwitchSetup { project: project.clone(), account, name: skill.name, path: skill.path, on: false };
    let Response::SetupFile { file } = window.ask(switch).await else { panic!() };
    assert_eq!((&file.path, &file.reach), (&shared, &vec![".claude".to_owned(), ".claude-2".to_owned()]));
    assert!(file.text.contains("\"plan\": \"off\"") && !file.text.contains("very-private"));
    assert!(!std::fs::read_to_string(&shared).unwrap().contains("plan"), "nothing changes before it is saved");
    let base = file.disk.map(|disk| disk.version);
    let save = |text: String, base| Request::SaveSetup { project: project.clone(), path: shared.clone(), text, base };
    window.ask(save(file.text, base.clone())).await;
    let saved = std::fs::read_to_string(&shared).unwrap();
    assert!(saved.contains("very-private") && saved.contains("\"off\""), "{saved}");
    assert!(list().await.iter().all(|a| a.resources.iter().any(|r| r.name == "plan" && r.state == ResourceState::Off)));
    assert_eq!(window.link.request(save("{}".into(), base)).await.unwrap_err().code, "document_changed");

    let Response::SetupFile { file } = window.ask(Request::OpenSetup { project: project.clone(), path: shared.clone() }).await else { panic!() };
    assert_eq!(file.edits.len(), 1);
    assert!(!file.edits[0].old.contains("very-private"));
    window.ask(save(file.edits[0].old.clone(), file.disk.map(|disk| disk.version))).await;
    let back = std::fs::read_to_string(&shared).unwrap();
    assert!(back.contains("very-private") && !back.contains("plan"));
    let refused = window.link.request(Request::OpenSetup { project: project.clone(), path: other }).await.unwrap_err();
    assert_eq!(refused.code, "setup_unknown");
}

#[tokio::test]
async fn a_missing_tool_is_installed_with_the_command_the_user_saw() {
    let mut home = Home::new();
    // Stands in for the network. The installer it returns only leaves a file.
    let curl = home
        .put("bin/curl", "#!/bin/sh\ncase \"$*\" in *install.sh*) echo 'echo set up; touch \"$HOME/installed\"';; *) echo '{\"version\":\"9.8.7\"}';; esac\n");
    std::fs::set_permissions(&curl, Permissions::from_mode(0o755)).unwrap();
    let path = format!("{}:{}", home.folder.path().join("bin").display(), std::env::var("PATH").unwrap());
    home.core = Some(home.command().env("PATH", path).env("DESK_ANTIGRAVITY", "/nowhere/agy").spawn().unwrap());
    let window = home.window().await;
    let list = async || {
        let Response::Installs { installs, runs } = window.ask(Request::ListInstalls).await else { panic!() };
        (installs, runs)
    };
    let (installs, _) = list().await;
    let of = |tool| installs.iter().find(|i| i.tool == tool).unwrap();
    assert_eq!(of(Tool::Codex).command, None, "nobody knows how the stand-in was installed");
    assert!(of(Tool::Antigravity).places.iter().any(|place| place.ends_with(".local/bin/agy")));
    let command = of(Tool::Antigravity).command.clone().unwrap();
    let Response::Version { version } = window.ask(Request::LatestVersion { tool: Tool::Antigravity }).await else { panic!() };
    assert_eq!(version, "9.8.7");
    let refused = window.link.request(Request::RunInstall { tool: Tool::Antigravity, command: "touch other".into() }).await;
    assert_eq!(refused.unwrap_err().code, "setup_command_changed");
    window.ask(Request::RunInstall { tool: Tool::Antigravity, command }).await;
    let ended = async {
        loop {
            if let Some(run) = list().await.1.pop().filter(|run| run.state != JobState::Running) {
                return run;
            }
            sleep(Duration::from_millis(50)).await;
        }
    };
    let run = timeout(LIMIT, ended).await.unwrap();
    assert_eq!((run.exit_code, run.output.trim()), (Some(0), "set up"));
    assert!(home.folder.path().join("installed").exists());
}
