//! file: crates/infrastructure/src/storage.rs
//! importable: yes
//!
//! One database lists the projects. Every project keeps its sessions in a database of its own,
//! which can be moved or deleted separately.
//!
//! description: Stores projects, sessions and conversation steps in SQLite.

// NOTE: Answers and command output are left out of the stored steps. The AI tool already keeps
// them in its history and a second copy would double the space.

use application::Failure;
use application::contracts::{AccountStore, CheckpointStore, Draft, DraftStore, Edit, EditStore, ProjectStore, RulingStore, SessionStore};
use domain::{Account, AccountId, Body, Checkpoint, Entry, EntryId, Project, ProjectId, Ruling, RulingId, Session, SessionId};
use rusqlite::{Connection, OptionalExtension, Row, params};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

// Each text raises the version by one. A released text never changes, a new one is added.
const APPLICATION: &[&str] = &[
    "CREATE TABLE projects (
    id TEXT PRIMARY KEY, path TEXT NOT NULL UNIQUE, name TEXT NOT NULL, opened TEXT NOT NULL
) STRICT;",
    "CREATE TABLE accounts (
    id TEXT PRIMARY KEY, tool TEXT NOT NULL, home TEXT NOT NULL, name TEXT NOT NULL, linked INTEGER NOT NULL,
    place INTEGER NOT NULL, UNIQUE(tool, home)
) STRICT;",
    "CREATE TABLE edits (seq INTEGER PRIMARY KEY, path TEXT NOT NULL, old TEXT NOT NULL, at TEXT NOT NULL) STRICT;
CREATE INDEX edits_path ON edits(path, seq);",
];
const PROJECT: &[&str] = &[
    "CREATE TABLE sessions (
    id TEXT PRIMARY KEY, source TEXT, title TEXT NOT NULL, state TEXT NOT NULL, approvals TEXT NOT NULL,
    created TEXT NOT NULL, used TEXT NOT NULL
) STRICT;
CREATE TABLE entries (
    seq INTEGER PRIMARY KEY, id TEXT NOT NULL UNIQUE, session TEXT NOT NULL REFERENCES sessions(id),
    source TEXT, body TEXT NOT NULL, created TEXT NOT NULL
) STRICT;
CREATE INDEX entries_session ON entries(session, seq);",
    "ALTER TABLE sessions ADD COLUMN kind TEXT NOT NULL DEFAULT 'lead';
ALTER TABLE sessions ADD COLUMN origin TEXT;
CREATE TABLE drafts (path TEXT PRIMARY KEY, base TEXT, text TEXT NOT NULL, saved TEXT NOT NULL) STRICT;",
    "ALTER TABLE sessions ADD COLUMN tool TEXT NOT NULL DEFAULT 'codex';",
    "ALTER TABLE sessions ADD COLUMN account TEXT;",
    "ALTER TABLE sessions ADD COLUMN policy TEXT NOT NULL DEFAULT '{\"when\":\"ask\"}';
ALTER TABLE sessions ADD COLUMN past TEXT NOT NULL DEFAULT '[]';
CREATE TABLE checkpoints (session TEXT PRIMARY KEY REFERENCES sessions(id), body TEXT NOT NULL, saved TEXT NOT NULL) STRICT;",
    "ALTER TABLE sessions ADD COLUMN parent TEXT;
CREATE TABLE rulings (
    id TEXT PRIMARY KEY, session TEXT NOT NULL, title TEXT NOT NULL, wording TEXT NOT NULL, document TEXT NOT NULL,
    response TEXT NOT NULL, question TEXT, reason TEXT, replaces TEXT, state TEXT NOT NULL, proposed TEXT NOT NULL, settled TEXT
) STRICT;",
];
// Times are stored in UTC.
const NOW: &str = "strftime('%Y-%m-%dT%H:%M:%fZ', 'now')";

type Shared = Arc<Mutex<Connection>>;

/// All databases of the application below one folder.
pub struct Storage {
    folder: PathBuf,
    application: Mutex<Connection>,
    projects: Mutex<HashMap<ProjectId, Shared>>,
}

impl Storage {
    /// Opens the storage and creates it on first use.
    pub fn open(folder: &Path) -> Result<Self, Failure> {
        let application = Mutex::new(open(&folder.join("application.db"), APPLICATION)?);
        Ok(Storage { folder: folder.into(), application, projects: Mutex::default() })
    }

    fn project(&self, id: &ProjectId) -> Result<Shared, Failure> {
        let mut projects = self.projects.lock().unwrap();
        if let Some(found) = projects.get(id) {
            return Ok(found.clone());
        }
        let opened = Arc::new(Mutex::new(open(&self.folder.join("projects").join(&id.0).join("project.db"), PROJECT)?));
        projects.insert(id.clone(), opened.clone());
        Ok(opened)
    }
}

fn failed(error: impl std::fmt::Display) -> Failure {
    Failure::safe("storage_failed", error)
}

// A leftover write-ahead log means the last run did not close the database, so its content is
// checked before use.
fn open(path: &Path, steps: &[&str]) -> Result<Connection, Failure> {
    fs::create_dir_all(path.parent().unwrap_or(Path::new("."))).map_err(failed)?;
    let unclean = path.with_extension("db-wal").exists();
    let mut db = Connection::open(path).map_err(failed)?;
    db.execute_batch("PRAGMA journal_mode = WAL; PRAGMA synchronous = FULL; PRAGMA foreign_keys = ON;").map_err(failed)?;
    if unclean {
        let result: String = db.query_row("PRAGMA quick_check", [], |r| r.get(0)).map_err(failed)?;
        if result != "ok" {
            return Err(Failure::new("storage_damaged", format!("{}: {result}", path.display())));
        }
    }
    migrate(&mut db, path, steps)?;
    Ok(db)
}

fn migrate(db: &mut Connection, path: &Path, steps: &[&str]) -> Result<(), Failure> {
    let version: usize = db.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0)).map_err(failed)? as usize;
    if version > steps.len() {
        return Err(Failure::new("storage_newer", format!("{} was written by a newer version", path.display())));
    }
    if version == steps.len() {
        return Ok(());
    }
    if version > 0 {
        let copy = path.with_extension(format!("v{version}.db"));
        let _ = fs::remove_file(&copy);
        db.execute("VACUUM INTO ?1", [copy.to_string_lossy()]).map_err(failed)?;
    }
    let change = db.transaction().map_err(failed)?;
    for step in &steps[version..] {
        change.execute_batch(step).map_err(failed)?;
    }
    change.pragma_update(None, "user_version", steps.len() as i64).map_err(failed)?;
    change.commit().map_err(failed)
}

// --- Projects ---

fn project(row: &Row) -> rusqlite::Result<Project> {
    Ok(Project { id: ProjectId(row.get(0)?), path: row.get(1)?, name: row.get(2)? })
}

impl ProjectStore for Storage {
    fn find(&self, path: &str) -> Result<Option<Project>, Failure> {
        let db = self.application.lock().unwrap();
        db.query_row("SELECT id, path, name FROM projects WHERE path = ?1", [path], project).optional().map_err(failed)
    }

    fn save(&self, project: &Project) -> Result<(), Failure> {
        let text = format!("INSERT INTO projects VALUES (?1, ?2, ?3, {NOW}) ON CONFLICT(id) DO UPDATE SET path = ?2, name = ?3, opened = {NOW}");
        self.application.lock().unwrap().execute(&text, params![project.id.0, project.path, project.name]).map(drop).map_err(failed)
    }

    fn recent(&self) -> Result<Vec<Project>, Failure> {
        let db = self.application.lock().unwrap();
        let mut query = db.prepare("SELECT id, path, name FROM projects ORDER BY opened DESC").map_err(failed)?;
        query.query_map([], project).and_then(Iterator::collect).map_err(failed)
    }
}

// --- Accounts ---

impl AccountStore for Storage {
    fn accounts(&self) -> Result<Vec<Account>, Failure> {
        let db = self.application.lock().unwrap();
        let mut query = db.prepare("SELECT id, tool, home, name, linked FROM accounts ORDER BY place, id").map_err(failed)?;
        let rows = query.query_map([], |r| Ok((r.get(0)?, r.get::<_, String>(1)?, r.get(2)?, r.get(3)?, r.get(4)?))).map_err(failed)?;
        rows.map(|row| {
            let (id, tool, home, name, linked) = row.map_err(failed)?;
            Ok(Account { id: AccountId(id), tool: serde_json::from_value(tool.into()).map_err(failed)?, home, name, linked })
        })
        .collect()
    }

    fn save_account(&self, account: &Account) -> Result<(), Failure> {
        let text = "INSERT INTO accounts VALUES (?1, ?2, ?3, ?4, ?5, (SELECT COALESCE(MAX(place), 0) + 1 FROM accounts)) ON CONFLICT(id) DO UPDATE SET name = ?4, linked = ?5";
        let tool = word("tool", &json!({ "tool": account.tool }));
        let db = self.application.lock().unwrap();
        db.execute(text, params![account.id.0, tool, account.home, account.name, account.linked]).map(drop).map_err(failed)
    }

    fn arrange(&self, order: &[AccountId]) -> Result<(), Failure> {
        let mut db = self.application.lock().unwrap();
        let change = db.transaction().map_err(failed)?;
        for (place, id) in order.iter().enumerate() {
            change.execute("UPDATE accounts SET place = ?1 WHERE id = ?2", params![place as i64, id.0]).map_err(failed)?;
        }
        change.commit().map_err(failed)
    }
}

// --- Changes to the files of tools ---

impl EditStore for Storage {
    fn edits(&self, path: &str) -> Result<Vec<Edit>, Failure> {
        let db = self.application.lock().unwrap();
        let mut query = db.prepare("SELECT at, old FROM edits WHERE path = ?1 ORDER BY seq DESC LIMIT 50").map_err(failed)?;
        let rows = query.query_map([path], |r| Ok(Edit { at: r.get(0)?, old: r.get(1)? })).map_err(failed)?;
        rows.collect::<Result<_, _>>().map_err(failed)
    }

    fn save_edit(&self, path: &str, old: &str) -> Result<(), Failure> {
        let text = format!("INSERT INTO edits (path, old, at) VALUES (?1, ?2, {NOW})");
        self.application.lock().unwrap().execute(&text, params![path, old]).map(drop).map_err(failed)
    }
}

// --- Sessions ---

// A plain variant is stored as its name.
fn word(value: impl serde_json::value::Index + Copy, from: &Value) -> String {
    from[value].as_str().unwrap_or_default().into()
}

impl SessionStore for Storage {
    fn sessions(&self, project: &ProjectId) -> Result<Vec<Session>, Failure> {
        let shared = self.project(project)?;
        let db = shared.lock().unwrap();
        let mut query = db
            .prepare("SELECT id, source, title, state, approvals, kind, origin, tool, account, policy, past, parent FROM sessions ORDER BY used DESC")
            .map_err(failed)?;
        let rows = query
            .query_map([], |r| {
                let words = (r.get::<_, String>(3)?, r.get::<_, String>(4)?, r.get::<_, String>(5)?, r.get::<_, String>(7)?);
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    words,
                    r.get(6)?,
                    r.get::<_, Option<String>>(8)?,
                    (r.get::<_, String>(9)?, r.get::<_, String>(10)?),
                    r.get::<_, Option<String>>(11)?,
                ))
            })
            .map_err(failed)?;
        rows.map(|row| {
            let (id, source, title, (state, approvals, kind, tool), origin, account, (policy, past), parent) = row.map_err(failed)?;
            Ok(Session {
                id: SessionId(id),
                project: project.clone(),
                tool: serde_json::from_value(tool.into()).map_err(failed)?,
                account: account.map(AccountId),
                source,
                title,
                state: serde_json::from_value(state.into()).map_err(failed)?,
                approvals: serde_json::from_value(approvals.into()).map_err(failed)?,
                kind: serde_json::from_value(kind.into()).map_err(failed)?,
                origin,
                parent: parent.map(SessionId),
                policy: serde_json::from_str(&policy).map_err(failed)?,
                past: serde_json::from_str(&past).map_err(failed)?,
            })
        })
        .collect()
    }

    fn save_session(&self, session: &Session) -> Result<(), Failure> {
        let words = json!({ "state": session.state, "approvals": session.approvals, "kind": session.kind, "tool": session.tool });
        let text = format!(
            "INSERT INTO sessions (id, source, title, state, approvals, kind, origin, tool, account, policy, past, parent, created, used) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, {NOW}, {NOW}) ON CONFLICT(id) DO UPDATE SET source = ?2, title = ?3, state = ?4, tool = ?8, account = ?9, policy = ?10, past = ?11, used = {NOW}"
        );
        let shared = self.project(&session.project)?;
        let db = shared.lock().unwrap();
        db.execute(
            &text,
            params![
                session.id.0,
                session.source,
                session.title,
                word("state", &words),
                word("approvals", &words),
                word("kind", &words),
                session.origin,
                word("tool", &words),
                session.account.as_ref().map(|a| &a.0),
                serde_json::to_string(&session.policy).map_err(failed)?,
                serde_json::to_string(&session.past).map_err(failed)?,
                session.parent.as_ref().map(|p| &p.0)
            ],
        )
        .map(drop)
        .map_err(failed)
    }

    fn entries(&self, session: &Session) -> Result<Vec<Entry>, Failure> {
        let shared = self.project(&session.project)?;
        let db = shared.lock().unwrap();
        let mut query = db.prepare("SELECT id, source, body FROM entries WHERE session = ?1 ORDER BY seq").map_err(failed)?;
        let rows = query.query_map([&session.id.0], |r| Ok((r.get(0)?, r.get(1)?, r.get::<_, String>(2)?))).map_err(failed)?;
        rows.map(|row| {
            let (id, source, body) = row.map_err(failed)?;
            Ok(Entry { id: EntryId(id), source, body: serde_json::from_str(&body).map_err(failed)? })
        })
        .collect()
    }

    fn save_entry(&self, session: &Session, entry: &Entry) -> Result<(), Failure> {
        let mut body = entry.body.clone();
        match &mut body {
            Body::Agent { text, .. } => *text = None,
            Body::Command { output, .. } => output.clear(),
            _ => {}
        }
        let body = serde_json::to_string(&body).map_err(failed)?;
        let text = format!(
            "INSERT INTO entries (id, session, source, body, created) VALUES (?1, ?2, ?3, ?4, {NOW}) ON CONFLICT(id) DO UPDATE SET source = ?3, body = ?4"
        );
        let shared = self.project(&session.project)?;
        let db = shared.lock().unwrap();
        db.execute(&text, params![entry.id.0, session.id.0, entry.source, body]).map(drop).map_err(failed)
    }
}

impl CheckpointStore for Storage {
    fn checkpoint(&self, session: &Session) -> Result<Option<Checkpoint>, Failure> {
        let shared = self.project(&session.project)?;
        let db = shared.lock().unwrap();
        let body: Option<String> = db.query_row("SELECT body FROM checkpoints WHERE session = ?1", [&session.id.0], |r| r.get(0)).optional().map_err(failed)?;
        body.map(|b| serde_json::from_str(&b).map_err(failed)).transpose()
    }

    fn save_checkpoint(&self, session: &Session, checkpoint: &Checkpoint) -> Result<(), Failure> {
        let text = format!("INSERT INTO checkpoints VALUES (?1, ?2, {NOW}) ON CONFLICT(session) DO UPDATE SET body = ?2, saved = {NOW}");
        let body = serde_json::to_string(checkpoint).map_err(failed)?;
        let shared = self.project(&session.project)?;
        shared.lock().unwrap().execute(&text, params![session.id.0, body]).map(drop).map_err(failed)
    }
}

// --- Decisions ---

impl RulingStore for Storage {
    fn rulings(&self, project: &ProjectId) -> Result<Vec<Ruling>, Failure> {
        let shared = self.project(project)?;
        let db = shared.lock().unwrap();
        let mut query = db
            .prepare(
                "SELECT id, session, title, wording, document, response, question, reason, replaces, state FROM rulings ORDER BY proposed DESC, rowid DESC",
            )
            .map_err(failed)?;
        let rows = query
            .query_map([], |r| {
                let ruling = Ruling {
                    id: RulingId(r.get(0)?),
                    project: project.clone(),
                    session: SessionId(r.get(1)?),
                    title: r.get(2)?,
                    wording: r.get(3)?,
                    document: r.get(4)?,
                    response: r.get(5)?,
                    question: r.get(6)?,
                    reason: r.get(7)?,
                    replaces: r.get::<_, Option<String>>(8)?.map(RulingId),
                    state: domain::RulingState::Proposed,
                };
                Ok((ruling, r.get::<_, String>(9)?))
            })
            .map_err(failed)?;
        rows.map(|row| {
            let (ruling, state) = row.map_err(failed)?;
            Ok(Ruling { state: serde_json::from_value(state.into()).map_err(failed)?, ..ruling })
        })
        .collect()
    }

    fn save_rulings(&self, project: &ProjectId, rulings: &[Ruling]) -> Result<(), Failure> {
        let text = format!(
            "INSERT INTO rulings VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, {NOW}, NULL) ON CONFLICT(id) DO UPDATE SET title = ?3, wording = ?4, document = ?5, state = ?10, settled = {NOW}"
        );
        let shared = self.project(project)?;
        let mut db = shared.lock().unwrap();
        let change = db.transaction().map_err(failed)?;
        for r in rulings {
            let state = word("state", &json!({ "state": r.state }));
            let replaces = r.replaces.as_ref().map(|old| &old.0);
            change
                .execute(&text, params![r.id.0, r.session.0, r.title, r.wording, r.document, r.response, r.question, r.reason, replaces, state])
                .map_err(failed)?;
        }
        change.commit().map_err(failed)
    }
}

// --- Drafts ---

impl DraftStore for Storage {
    fn drafts(&self, project: &ProjectId) -> Result<Vec<String>, Failure> {
        let shared = self.project(project)?;
        let db = shared.lock().unwrap();
        let mut query = db.prepare("SELECT path FROM drafts ORDER BY path").map_err(failed)?;
        query.query_map([], |r| r.get(0)).and_then(Iterator::collect).map_err(failed)
    }

    fn draft(&self, project: &ProjectId, path: &str) -> Result<Option<Draft>, Failure> {
        let shared = self.project(project)?;
        let db = shared.lock().unwrap();
        db.query_row("SELECT text, base FROM drafts WHERE path = ?1", [path], |r| Ok(Draft { text: r.get(0)?, base: r.get(1)? })).optional().map_err(failed)
    }

    fn save_draft(&self, project: &ProjectId, path: &str, draft: &Draft) -> Result<(), Failure> {
        let text = format!("INSERT INTO drafts VALUES (?1, ?2, ?3, {NOW}) ON CONFLICT(path) DO UPDATE SET base = ?2, text = ?3, saved = {NOW}");
        let shared = self.project(project)?;
        shared.lock().unwrap().execute(&text, params![path, draft.base, draft.text]).map(drop).map_err(failed)
    }

    fn drop_draft(&self, project: &ProjectId, path: &str) -> Result<(), Failure> {
        let shared = self.project(project)?;
        shared.lock().unwrap().execute("DELETE FROM drafts WHERE path = ?1", [path]).map(drop).map_err(failed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use domain::{AccountOrder, ApprovalMode, Delivery, Leg, QuotaPolicy, SessionKind, SessionState, Tool};

    fn session() -> Session {
        Session {
            id: SessionId("s".into()),
            project: ProjectId("p".into()),
            tool: Tool::Claude,
            account: Some(AccountId("a".into())),
            source: None,
            title: "Merhaba".into(),
            state: SessionState::AwaitingApproval,
            approvals: ApprovalMode::AskFirst,
            kind: SessionKind::Question,
            origin: Some("docs/a.md".into()),
            parent: Some(SessionId("lead".into())),
            policy: QuotaPolicy::HandOff { order: AccountOrder::Listed, other_tools: true },
            past: vec![Leg { tool: Tool::Codex, account: None, source: "x".into() }],
        }
    }

    #[test]
    fn records_survive_a_restart_in_order() {
        let folder = tempfile::tempdir().unwrap();
        let store = Storage::open(folder.path()).unwrap();
        store.save_session(&session()).unwrap();
        let mut first = Entry { id: EntryId("b".into()), source: None, body: Body::User { text: "İlk 'soru'".into(), delivery: Delivery::Pending } };
        let second = Entry { id: EntryId("a".into()), source: Some("x".into()), body: Body::Agent { text: Some("cevap".into()), finished: true } };
        store.save_entry(&session(), &first).unwrap();
        store.save_entry(&session(), &second).unwrap();
        first.body = Body::User { text: "İlk 'soru'".into(), delivery: Delivery::Delivered };
        store.save_entry(&session(), &first).unwrap();
        drop(store);
        let store = Storage::open(folder.path()).unwrap();
        assert_eq!(store.sessions(&ProjectId("p".into())).unwrap(), [session()]);
        let read = store.entries(&session()).unwrap();
        assert_eq!(read[0], first);
        assert_eq!(read[1].body, Body::Agent { text: None, finished: true }, "answers stay with the tool");
    }

    #[test]
    fn accounts_keep_the_order_of_the_user() {
        let folder = tempfile::tempdir().unwrap();
        let store = Storage::open(folder.path()).unwrap();
        let account = |id: &str| Account { id: AccountId(id.into()), tool: Tool::Codex, home: format!("/{id}"), name: id.into(), linked: true };
        for id in ["b", "a", "c"] {
            store.save_account(&account(id)).unwrap();
        }
        store.arrange(&["c", "b", "a"].map(|id| AccountId(id.into()))).unwrap();
        store.save_account(&Account { linked: false, ..account("b") }).unwrap();
        store.save_account(&account("d")).unwrap();
        let read = store.accounts().unwrap();
        assert_eq!(read.iter().map(|a| (a.id.0.as_str(), a.linked)).collect::<Vec<_>>(), [("c", true), ("b", false), ("a", true), ("d", true)]);
    }

    // The first release text is applied alone, the way an existing installation has it.
    #[test]
    fn sessions_from_the_first_version_become_lead_sessions() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("projects/p/project.db");
        let old = open(&path, &PROJECT[..1]).unwrap();
        old.execute("INSERT INTO sessions VALUES ('s', NULL, 't', 'ready', 'tool_settings', '', '')", []).unwrap();
        drop(old);
        let read = Storage::open(folder.path()).unwrap().sessions(&ProjectId("p".into())).unwrap();
        assert_eq!((read[0].kind, read[0].tool, &read[0].origin), (SessionKind::Lead, Tool::Codex, &None));
        assert!(path.with_extension("v1.db").exists());
    }

    #[test]
    fn a_newer_database_is_refused_and_untouched() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("application.db");
        open(&path, APPLICATION).unwrap().pragma_update(None, "user_version", 99).unwrap();
        assert_eq!(Storage::open(folder.path()).err().unwrap().code, "storage_newer");
        let version: i64 = Connection::open(&path).unwrap().query_row("PRAGMA user_version", [], |r| r.get(0)).unwrap();
        assert_eq!(version, 99);
    }

    #[test]
    fn a_migration_keeps_a_copy_and_undoes_a_failed_step() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("test.db");
        open(&path, &["CREATE TABLE a (x TEXT);"]).unwrap().execute("INSERT INTO a VALUES ('old')", []).unwrap();
        assert!(open(&path, &["", "CREATE TABLE b (x TEXT); nonsense;"]).is_err());
        let db = open(&path, &["", "ALTER TABLE a ADD y TEXT;"]).unwrap();
        assert_eq!(db.query_row("SELECT x FROM a", [], |r| r.get::<_, String>(0)).unwrap(), "old");
        let copy = Connection::open(folder.path().join("test.v1.db")).unwrap();
        assert!(copy.prepare("SELECT y FROM a").is_err() && copy.prepare("SELECT x FROM a").is_ok());
        assert!(db.prepare("SELECT * FROM b").is_err());
    }
}
