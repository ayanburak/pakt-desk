//! file: crates/infrastructure/src/git.rs
//! importable: yes
//!
//! description: Reads a repository through the installed Git program.

// NOTE: Git gets no permission to refresh its index on the way. A view that only looks would
// otherwise write to the repository and report its own change as a new one.

use application::Failure;
use application::contracts::{ChangeKind, Commit, FileChange, GitStatus, Patch, Repository, Side};
use std::io::ErrorKind;
use std::path::Path;
use std::process::{Command, Output, Stdio};

const PAGE: usize = 100;
const LIMIT: usize = 1024 * 1024;

/// Git access through its command.
pub struct InstalledGit;

impl Repository for InstalledGit {
    fn status(&self, root: &Path) -> Result<Option<GitStatus>, Failure> {
        let inside = git(root, &["rev-parse", "--show-prefix"])?;
        if !inside.status.success() {
            let reason = String::from_utf8_lossy(&inside.stderr);
            // Any other reason, such as a foreign owner, is worth showing.
            return if reason.contains("not a git repository") { Ok(None) } else { Err(failed(&reason)) };
        }
        let prefix = String::from_utf8_lossy(&inside.stdout).trim_end().to_owned();
        let list = read(root, &["status", "--porcelain=v2", "--branch", "-z", "--untracked-files=all", "--", "."])?;
        Ok(Some(status(&list, &prefix)))
    }

    fn log(&self, root: &Path, skip: usize) -> Result<Vec<Commit>, Failure> {
        // A repository without a commit has no history and is no failure.
        if !git(root, &["rev-parse", "--verify", "--quiet", "HEAD"])?.status.success() {
            return Ok(Vec::new());
        }
        let (skip, count) = (format!("--skip={skip}"), format!("--max-count={PAGE}"));
        let list = read(root, &["log", "-z", &skip, &count, "--decorate=short", "--format=%H%x1f%an%x1f%at%x1f%D%x1f%s", "--", "."])?;
        Ok(list.split('\0').filter_map(commit).collect())
    }

    fn changes(&self, root: &Path, commit: &str) -> Result<Vec<FileChange>, Failure> {
        let list = read(root, &["show", "--format=", "--name-status", "-z", "--relative", "--first-parent", "-m", id(commit)?, "--"])?;
        let mut parts = list.split('\0').filter(|p| !p.is_empty());
        let mut found = Vec::new();
        while let (Some(letter), Some(path)) = (parts.next(), parts.next()) {
            // A renamed or copied file names its old place first.
            let path = if letter.starts_with(['R', 'C']) { parts.next().unwrap_or(path) } else { path };
            found.push(FileChange { path: path.into(), kind: kind(letter.chars().next().unwrap_or('M')), staged: false });
        }
        Ok(found)
    }

    fn diff(&self, root: &Path, path: &str, side: &Side) -> Result<Patch, Failure> {
        let base = ["--no-color", "--no-ext-diff", "--no-textconv", "--relative"];
        let mut arguments = vec![if matches!(side, Side::Commit(_)) { "show" } else { "diff" }];
        arguments.extend(base);
        match side {
            Side::Staged => arguments.push("--cached"),
            Side::Unstaged => {}
            Side::Untracked => arguments.extend(["--no-index", "--", "/dev/null"]),
            Side::Commit(commit) => arguments.extend(["--format=", "--first-parent", "-m", id(commit)?]),
        }
        if *side != Side::Untracked {
            arguments.push("--");
        }
        arguments.push(path);
        let output = git(root, &arguments)?;
        // A comparison with nothing reports the difference as code one.
        if !output.status.success() && !(*side == Side::Untracked && output.status.code() == Some(1)) {
            return Err(failed(&String::from_utf8_lossy(&output.stderr)));
        }
        let cut = output.stdout.len() > LIMIT;
        Ok(Patch { text: String::from_utf8_lossy(&output.stdout[..output.stdout.len().min(LIMIT)]).into_owned(), cut })
    }
}

fn git(root: &Path, arguments: &[&str]) -> Result<Output, Failure> {
    let mut command = Command::new("git");
    command.args(["--no-optional-locks", "--literal-pathspecs", "-c", "core.quotepath=off", "-c", "core.fsmonitor=false"]).args(arguments);
    command.current_dir(root).env("LC_ALL", "C").env("GIT_TERMINAL_PROMPT", "0").stdin(Stdio::null());
    command.output().map_err(|e| match e.kind() {
        ErrorKind::NotFound => Failure::safe("git_missing", e),
        _ => failed(&e.to_string()),
    })
}

fn read(root: &Path, arguments: &[&str]) -> Result<String, Failure> {
    let output = git(root, arguments)?;
    if output.status.success() { Ok(String::from_utf8_lossy(&output.stdout).into_owned()) } else { Err(failed(&String::from_utf8_lossy(&output.stderr))) }
}

fn failed(detail: &str) -> Failure {
    Failure::safe("git_failed", detail.trim())
}

// The ID comes from a client. Anything else could be read as an option.
fn id(commit: &str) -> Result<&str, Failure> {
    if commit.len() >= 40 && commit.chars().all(|c| c.is_ascii_hexdigit()) { Ok(commit) } else { Err(failed("this is no commit")) }
}

fn kind(letter: char) -> ChangeKind {
    match letter {
        'A' | 'C' => ChangeKind::Added,
        'D' => ChangeKind::Deleted,
        'R' => ChangeKind::Renamed,
        'U' => ChangeKind::Conflicted,
        _ => ChangeKind::Modified,
    }
}

// Each record begins with its kind. The path is the last field and may contain spaces.
fn status(list: &str, prefix: &str) -> GitStatus {
    let mut found = GitStatus { branch: None, changes: Vec::new() };
    let mut records = list.split('\0');
    while let Some(record) = records.next() {
        let (mark, rest) = record.split_once(' ').unwrap_or_default();
        let fields = match mark {
            "#" => {
                found.branch = rest.strip_prefix("branch.head ").filter(|n| *n != "(detached)").map(Into::into).or(found.branch);
                continue;
            }
            "?" => 1,
            "1" => 8,
            "2" => 9,
            "u" => 10,
            _ => continue,
        };
        let Some(path) = rest.splitn(fields, ' ').last() else { continue };
        let path = path.strip_prefix(prefix).unwrap_or(path).to_owned();
        let mut add = |kind, staged| found.changes.push(FileChange { path: path.clone(), kind, staged });
        match mark {
            "?" => add(ChangeKind::Untracked, false),
            "u" => add(ChangeKind::Conflicted, false),
            _ => {
                let mut letters = rest.chars();
                for staged in [true, false] {
                    match letters.next() {
                        Some('.') | None => {}
                        Some(letter) => add(kind(letter), staged),
                    }
                }
                // The old place of a renamed file follows as a record of its own.
                if mark == "2" {
                    records.next();
                }
            }
        }
    }
    found
}

fn commit(record: &str) -> Option<Commit> {
    let mut fields = record.trim_start_matches('\n').splitn(5, '\u{1f}');
    let (id, author, time, refs) = (fields.next()?, fields.next()?, fields.next()?, fields.next()?);
    let refs = refs.split(", ").map(|r| r.trim_start_matches("HEAD -> ").trim_start_matches("tag: ")).filter(|r| !r.is_empty() && *r != "HEAD");
    Some(Commit { id: id.into(), author: author.into(), time: time.parse().ok()?, subject: fields.next()?.into(), refs: refs.map(Into::into).collect() })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    // The settings of the user stay out, a global signing rule would break the test.
    fn run(root: &Path, arguments: &[&str]) {
        let mut command = Command::new("git");
        command.args(["-c", "user.name=Test", "-c", "user.email=test@example.com"]).args(arguments).current_dir(root);
        let output = command.env("GIT_CONFIG_GLOBAL", "/dev/null").env("GIT_CONFIG_NOSYSTEM", "1").output().unwrap();
        assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    }

    fn change(path: &str, kind: ChangeKind, staged: bool) -> FileChange {
        FileChange { path: path.into(), kind, staged }
    }

    #[test]
    fn a_folder_without_a_repository_is_no_failure() {
        assert_eq!(InstalledGit.status(tempfile::tempdir().unwrap().path()).unwrap(), None);
    }

    #[test]
    fn changes_are_listed_below_the_opened_folder() {
        let home = tempfile::tempdir().unwrap();
        run(home.path(), &["init", "-q", "-b", "ana"]);
        assert!(InstalledGit.log(home.path(), 0).unwrap().is_empty());
        let sub = home.path().join("alt klasör");
        fs::create_dir(&sub).unwrap();
        for (path, text) in [("eski ad.md", "one\ntwo\nthree\n"), ("both.md", "a\n"), ("gone.md", "x\n")] {
            fs::write(sub.join(path), text).unwrap();
        }
        fs::write(home.path().join("outside.md"), "x").unwrap();
        run(home.path(), &["add", "."]);
        run(home.path(), &["commit", "-qm", "İlk kayıt"]);
        run(&sub, &["mv", "eski ad.md", "yeni ad.md"]);
        fs::write(sub.join("both.md"), "b\n").unwrap();
        run(&sub, &["add", "both.md"]);
        fs::write(sub.join("both.md"), "c\n").unwrap();
        fs::remove_file(sub.join("gone.md")).unwrap();
        fs::write(sub.join("new.md"), "ilk\n").unwrap();
        fs::write(home.path().join("outside.md"), "y").unwrap();

        let status = InstalledGit.status(&sub).unwrap().unwrap();
        assert_eq!(status.branch.as_deref(), Some("ana"));
        let mut changes = status.changes;
        changes.sort_by_key(|c| (c.path.clone(), !c.staged));
        assert_eq!(
            changes,
            [
                change("both.md", ChangeKind::Modified, true),
                change("both.md", ChangeKind::Modified, false),
                change("gone.md", ChangeKind::Deleted, false),
                change("new.md", ChangeKind::Untracked, false),
                change("yeni ad.md", ChangeKind::Renamed, true),
            ]
        );
        let text = |path: &str, side: Side| InstalledGit.diff(&sub, path, &side).unwrap().text;
        assert!(text("both.md", Side::Staged).contains("-a\n+b"));
        assert!(text("both.md", Side::Unstaged).contains("-b\n+c"));
        assert!(text("new.md", Side::Untracked).contains("+ilk"));

        let log = InstalledGit.log(&sub, 0).unwrap();
        assert_eq!((log.len(), log[0].subject.as_str(), log[0].refs.as_slice()), (1, "İlk kayıt", ["ana".to_owned()].as_slice()));
        assert!(InstalledGit.log(&sub, 1).unwrap().is_empty());
        let changed = InstalledGit.changes(&sub, &log[0].id).unwrap();
        assert_eq!(changed.len(), 3, "a file outside the opened folder is left out");
        assert!(text("both.md", Side::Commit(log[0].id.clone())).contains("+a"));
    }

    #[test]
    fn an_option_cannot_pose_as_a_commit() {
        assert_eq!(InstalledGit.changes(Path::new("/"), "--output=/tmp/x").unwrap_err().code, "git_failed");
    }
}
