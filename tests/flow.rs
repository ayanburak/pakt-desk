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
    Request::StartSession { project: project.into(), tool, approvals, kind: SessionKind::Lead, origin: None, first: None }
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
        command.env_remove("CLAUDE_CONFIG_DIR");
        for tool in ["codex", "claude", "antigravity"] {
            let program = format!("{}/../../tests/{tool}_stand_in.py", env!("CARGO_MANIFEST_DIR"));
            command.env(format!("WORKSPACE_{}", tool.to_uppercase()), program);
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
        tool: Tool::Codex,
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
        let request = Request::StartSession { project: project.clone(), tool, approvals: ApprovalMode::AskFirst, kind, origin: None, first };
        let Response::Session { session } = window.ask(request).await else { panic!() };
        window.attach(&project, &session.id, None).await;
        window.until("the answer", |w| w.state == SessionState::Ready && !w.answers().is_empty()).await;
        assert_eq!(window.answers(), [format!("{} {limits}", home.places().aside().display())]);
    }
}

#[tokio::test]
async fn a_missing_tool_is_shown_openly() {
    let mut home = Home::new();
    home.core = Some(home.command().env("WORKSPACE_CODEX", "/nowhere/codex").spawn().unwrap());
    let window = home.window().await;
    let Response::Tools { tools } = window.ask(Request::ListTools).await else { panic!() };
    let versions: Vec<_> = tools.iter().map(|t| (t.tool, t.version.as_deref())).collect();
    assert_eq!(versions, [(Tool::Codex, None), (Tool::Claude, Some("2.1.356")), (Tool::Antigravity, Some("1.6.2"))]);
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
