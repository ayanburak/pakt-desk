//! file: crates/infrastructure/src/files.rs
//! importable: yes
//!
//! description: Reads, saves, lists and watches the text files of a project folder.

// NOTE: A save writes a new file beside the old one and then swaps the names. An interruption
// leaves either the old or the new text and never a part of both. The new file takes over the
// access rights, extended attributes and hard links are lost.
//
// XXX: Another program can still write between the last comparison and the swap. The gap is
// a few microseconds long and no portable operation closes it.

use application::Failure;
use application::contracts::{DiskText, ProjectFiles, Watch};
use ignore::WalkBuilder;
use notify::{RecommendedWatcher, RecursiveMode, Watcher};
use rustix::fs::{CWD, RenameFlags, renameat_with};
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use std::fs::{self, File, OpenOptions};
use std::io::{ErrorKind, Write};
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use tokio::sync::mpsc::Sender;

const LIMIT: u64 = 5 * 1024 * 1024;
// Agent settings are usually hidden or ignored by Git, but people read and edit them here.
const KEPT: [&str; 2] = [".claude", ".codex"];
const SKIPPED: [&str; 6] = [".git", ".venv", "__pycache__", "node_modules", "target", "worktrees"];
const BYTES_LIMIT: u64 = 20 * 1024 * 1024;

static NUMBER: AtomicU64 = AtomicU64::new(0);

/// File access on the local disk.
pub struct LocalFiles;

impl ProjectFiles for LocalFiles {
    fn list(&self, root: &Path) -> Result<Vec<String>, Failure> {
        let mut found = Vec::new();
        walk(root, |path, folder| {
            if !folder
                && !is_temporary(path)
                && let Some(name) = path.strip_prefix(root).ok().and_then(Path::to_str)
            {
                found.push(name.to_owned());
            }
        });
        found.sort_by_key(|p| p.to_lowercase());
        Ok(found)
    }

    fn read(&self, root: &Path, path: &str) -> Result<Option<DiskText>, Failure> {
        let target = resolve(root, path)?;
        sweep(&target);
        match fs::metadata(&target) {
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(failed(e)),
            Ok(m) if m.len() > LIMIT => return Err(Failure::safe("document_large", format!("{} bytes", m.len()))),
            Ok(_) => {}
        }
        let bytes = fs::read(&target).map_err(failed)?;
        let version = version(&bytes);
        let text = String::from_utf8(bytes).map_err(|e| Failure::safe("document_unreadable", e))?;
        Ok(Some(DiskText { text, version }))
    }

    fn bytes(&self, root: &Path, path: &str) -> Result<Vec<u8>, Failure> {
        let target = resolve(root, path)?;
        match fs::metadata(&target) {
            Ok(m) if m.len() > BYTES_LIMIT => Err(Failure::safe("image_large", format!("{} bytes", m.len()))),
            _ => fs::read(&target).map_err(failed),
        }
    }

    fn write(&self, root: &Path, path: &str, text: &str, base: Option<&str>) -> Result<String, Failure> {
        let target = resolve(root, path)?;
        let folder = target.parent().ok_or_else(|| Failure::safe("path_outside", path))?;
        let changed = || Failure::safe("document_changed", "the file on disk is not the one the edit began with");
        let same = || Ok::<_, Failure>(self.read(root, path)?.map(|d| d.version).as_deref() == base);
        if !same()? {
            return Err(changed());
        }
        let temp = folder.join(format!(".save-{}-{}.tmp", std::process::id(), NUMBER.fetch_add(1, Ordering::Relaxed)));
        let swap = || -> Result<(), Failure> {
            let mut file = OpenOptions::new().write(true).create_new(true).open(&temp).map_err(failed)?;
            file.write_all(text.as_bytes()).map_err(failed)?;
            if let Ok(old) = fs::metadata(&target) {
                file.set_permissions(old.permissions()).map_err(failed)?;
            }
            file.sync_all().map_err(failed)?;
            if !same()? {
                return Err(changed());
            }
            match base {
                Some(_) => fs::rename(&temp, &target).map_err(failed),
                // A file that appeared meanwhile is never replaced.
                None => renameat_with(CWD, &temp, CWD, &target, RenameFlags::NOREPLACE).map_err(|_| changed()),
            }
        };
        if let Err(failure) = swap() {
            let _ = fs::remove_file(&temp);
            return Err(failure);
        }
        // The text is in place already, only its survival of a power loss is less certain.
        if let Err(error) = File::open(folder).and_then(|f| f.sync_all()) {
            tracing::warn!(%error, "the folder could not be synced");
        }
        Ok(version(text.as_bytes()))
    }

    fn watch(&self, root: &Path, changed: Sender<()>) -> Result<Box<dyn Watch>, Failure> {
        let watcher = notify::recommended_watcher(move |event: notify::Result<notify::Event>| {
            let matters = match event {
                Ok(event) => !event.kind.is_access() && (event.need_rescan() || event.paths.iter().any(|p| !is_temporary(p))),
                Err(_) => true,
            };
            // The queue holds one signal, several changes in a row become one.
            if matters {
                let _ = changed.try_send(());
            }
        })
        .map_err(|e| Failure::safe("watch_failed", e))?;
        let mut watch = FolderWatch { watcher, root: root.into(), folders: HashSet::new() };
        watch.refresh();
        Ok(Box::new(watch))
    }
}

struct FolderWatch {
    watcher: RecommendedWatcher,
    root: PathBuf,
    folders: HashSet<PathBuf>,
}

// Only folders that can hold a listed document are watched. A recursive watch would also cover
// dependency folders and use up the limit of the system.
impl Watch for FolderWatch {
    fn refresh(&mut self) {
        let mut now = HashSet::new();
        walk(&self.root, |path, folder| {
            if folder {
                now.insert(path.to_path_buf());
            }
        });
        for gone in self.folders.difference(&now).filter(|f| !f.ends_with(".git")) {
            let _ = self.watcher.unwatch(gone);
        }
        for new in now.difference(&self.folders) {
            if let Err(error) = self.watcher.watch(new, RecursiveMode::NonRecursive) {
                tracing::warn!(%error, "a folder is not watched");
            }
        }
        // A commit changes only files in here. Folders below it hold the content of the repository
        // and stay out.
        let repository = self.root.join(".git");
        if repository.is_dir() {
            if !self.folders.contains(&repository)
                && let Err(error) = self.watcher.watch(&repository, RecursiveMode::NonRecursive)
            {
                tracing::warn!(%error, "the repository is not watched");
            }
            now.insert(repository);
        }
        self.folders = now;
    }
}

fn walk(root: &Path, mut visit: impl FnMut(&Path, bool)) {
    let skip = |entry: &ignore::DirEntry| !entry.file_name().to_str().is_some_and(|n| SKIPPED.contains(&n));
    let kept = KEPT.iter().map(|n| root.join(n)).filter(|p| p.is_dir());
    let own = kept.map(|p| WalkBuilder::new(p).standard_filters(false).filter_entry(skip).build());
    let main = WalkBuilder::new(root)
        .hidden(false)
        .filter_entry(move |e| skip(e) && (e.depth() != 1 || !e.file_name().to_str().is_some_and(|n| KEPT.contains(&n))))
        .build();
    for entry in std::iter::once(main).chain(own).flatten().flatten() {
        visit(entry.path(), entry.file_type().is_some_and(|t| t.is_dir()));
    }
}

// A core that was killed during a save leaves its temporary file in the project. Only one core runs
// at a time, so a file with another process number belongs to nobody.
fn sweep(target: &Path) {
    let own = format!(".save-{}-", std::process::id());
    let Some(entries) = target.parent().and_then(|f| fs::read_dir(f).ok()) else { return };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let numbers = name.to_str().and_then(|n| n.strip_prefix(".save-")?.strip_suffix(".tmp"));
        let ours = numbers.and_then(|n| n.split_once('-')).is_some_and(|(p, n)| p.parse::<u32>().is_ok() && n.parse::<u64>().is_ok());
        if ours && !name.to_string_lossy().starts_with(&own) {
            let _ = fs::remove_file(entry.path());
        }
    }
}

// Files that live only for a moment, the ones of a save and the locks of Git.
fn is_temporary(path: &Path) -> bool {
    path.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with(".save-") && n.ends_with(".tmp") || n.ends_with(".lock") && in_repository(path))
}

fn in_repository(path: &Path) -> bool {
    path.components().any(|c| c.as_os_str() == ".git")
}

// The real target counts. A link inside the project may point anywhere, following it blindly
// would let a project reach files the user never opened.
fn resolve(root: &Path, path: &str) -> Result<PathBuf, Failure> {
    let outside = || Failure::safe("path_outside", path);
    let relative = Path::new(path);
    if path.is_empty() || in_repository(relative) || !relative.components().all(|c| matches!(c, Component::Normal(_))) {
        return Err(outside());
    }
    let root = root.canonicalize().map_err(failed)?;
    let full = root.join(relative);
    let real = match full.canonicalize() {
        Ok(real) => real,
        Err(e) if e.kind() == ErrorKind::NotFound && !full.is_symlink() => {
            let folder = full.parent().ok_or_else(outside)?.canonicalize().map_err(|e| Failure::safe("document_missing", e))?;
            folder.join(full.file_name().ok_or_else(outside)?)
        }
        Err(e) => return Err(failed(e)),
    };
    if real.starts_with(&root) { Ok(real) } else { Err(outside()) }
}

// Times and sizes can repeat, the content itself cannot be mistaken.
fn version(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

fn failed(error: impl std::fmt::Display) -> Failure {
    Failure::safe("document_failed", error)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::{PermissionsExt, symlink};
    use std::time::Duration;

    fn folder() -> tempfile::TempDir {
        tempfile::tempdir().unwrap()
    }

    fn names(folder: &Path) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(folder).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
        names.sort();
        names
    }

    #[test]
    fn a_save_keeps_exact_bytes_and_access() {
        let home = folder();
        let path = home.path().join("a.md");
        fs::write(&path, "\u{feff}# Başlık\r\nson").unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o640)).unwrap();
        let old = LocalFiles.read(home.path(), "a.md").unwrap().unwrap();
        let text = old.text.replace("son", "yeni\r\n\n");
        let new = LocalFiles.write(home.path(), "a.md", &text, Some(&old.version)).unwrap();
        assert_eq!(fs::read(&path).unwrap(), "\u{feff}# Başlık\r\nyeni\r\n\n".as_bytes());
        assert_eq!(fs::metadata(&path).unwrap().permissions().mode() & 0o777, 0o640);
        assert_eq!(LocalFiles.read(home.path(), "a.md").unwrap().unwrap().version, new);
        assert_eq!(names(home.path()), ["a.md"]);
    }

    #[test]
    fn a_change_from_outside_is_never_overwritten() {
        let home = folder();
        let path = home.path().join("a.md");
        fs::write(&path, "one").unwrap();
        let old = LocalFiles.read(home.path(), "a.md").unwrap().unwrap().version;
        fs::write(&path, "agent").unwrap();
        assert_eq!(LocalFiles.write(home.path(), "a.md", "mine", Some(&old)).unwrap_err().code, "document_changed");
        assert_eq!(LocalFiles.write(home.path(), "a.md", "mine", None).unwrap_err().code, "document_changed");
        fs::remove_file(&path).unwrap();
        assert_eq!(LocalFiles.write(home.path(), "a.md", "mine", Some(&old)).unwrap_err().code, "document_changed");
        assert!(names(home.path()).is_empty());
        LocalFiles.write(home.path(), "a.md", "mine", None).unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "mine");
    }

    // A folder without write access stands in for a full disk or a lost permission.
    #[test]
    fn a_failed_save_leaves_the_old_text() {
        let home = folder();
        fs::write(home.path().join("a.md"), "old").unwrap();
        let old = LocalFiles.read(home.path(), "a.md").unwrap().unwrap().version;
        fs::set_permissions(home.path(), fs::Permissions::from_mode(0o500)).unwrap();
        let result = LocalFiles.write(home.path(), "a.md", "new", Some(&old));
        fs::set_permissions(home.path(), fs::Permissions::from_mode(0o700)).unwrap();
        assert_eq!(result.unwrap_err().code, "document_failed");
        assert_eq!(fs::read_to_string(home.path().join("a.md")).unwrap(), "old");
        assert_eq!(names(home.path()), ["a.md"]);
    }

    #[test]
    fn a_remainder_of_a_killed_save_is_removed() {
        let home = folder();
        let own = format!(".save-{}-0.tmp", std::process::id());
        for name in ["a.md", ".save-0-7.tmp", ".save-mine.tmp", &own] {
            fs::write(home.path().join(name), "x").unwrap();
        }
        LocalFiles.read(home.path(), "a.md").unwrap();
        let mut left = [own.as_str(), ".save-mine.tmp", "a.md"].map(String::from);
        left.sort();
        assert_eq!(names(home.path()), left);
    }

    // A reader that looks at any moment sees one of the two complete texts.
    #[test]
    fn a_reader_never_sees_half_a_save() {
        let home = folder();
        let path = home.path().join("a.md");
        let texts = ["a".repeat(300_000), "b".repeat(200_000)];
        fs::write(&path, &texts[0]).unwrap();
        let done = std::sync::atomic::AtomicBool::new(false);
        std::thread::scope(|scope| {
            scope.spawn(|| {
                while !done.load(Ordering::Relaxed) {
                    let seen = fs::read_to_string(&path).unwrap();
                    assert!(texts.contains(&seen), "{} bytes", seen.len());
                }
            });
            let mut base = LocalFiles.read(home.path(), "a.md").unwrap().unwrap().version;
            for n in 1..60 {
                base = LocalFiles.write(home.path(), "a.md", &texts[n % 2], Some(&base)).unwrap();
            }
            done.store(true, Ordering::Relaxed);
        });
    }

    #[test]
    fn paths_and_links_cannot_leave_the_project() {
        let (home, other) = (folder(), folder());
        fs::write(other.path().join("secret.md"), "x").unwrap();
        fs::write(home.path().join("real.md"), "x").unwrap();
        symlink(other.path().join("secret.md"), home.path().join("link.md")).unwrap();
        symlink(home.path().join("real.md"), home.path().join("inner.md")).unwrap();
        for path in ["../x.md", "/etc/x.md", "link.md", ".git/config", ""] {
            assert_eq!(LocalFiles.read(home.path(), path).unwrap_err().code, "path_outside", "{path}");
        }
        let base = LocalFiles.read(home.path(), "inner.md").unwrap().unwrap().version;
        LocalFiles.write(home.path(), "inner.md", "new", Some(&base)).unwrap();
        assert!(home.path().join("inner.md").is_symlink(), "a link stays a link");
        assert_eq!(fs::read_to_string(home.path().join("real.md")).unwrap(), "new");
    }

    #[test]
    fn the_list_leaves_out_ignored_folders_but_keeps_agent_settings() {
        let home = folder();
        for path in [".git/x.md", ".gitignore", "node_modules/p/x.md", "build/x.md", ".claude/docs/plan.md", ".hidden/x.md", "docs/B.md", "a.MD", "c.txt"] {
            fs::create_dir_all(home.path().join(path).parent().unwrap()).unwrap();
            fs::write(home.path().join(path), if path == ".gitignore" { "build\n.claude\n" } else { "x" }).unwrap();
        }
        let expected = [".claude/docs/plan.md", ".gitignore", ".hidden/x.md", "a.MD", "c.txt", "docs/B.md"];
        let mut found = LocalFiles.list(home.path()).unwrap();
        found.sort();
        assert_eq!(found, expected);
    }

    #[test]
    fn unreadable_content_is_explained() {
        let home = folder();
        fs::write(home.path().join("a.md"), [0xff, 0xfe]).unwrap();
        File::create(home.path().join("b.md")).unwrap().set_len(LIMIT + 1).unwrap();
        assert_eq!(LocalFiles.read(home.path(), "a.md").unwrap_err().code, "document_unreadable");
        assert_eq!(LocalFiles.read(home.path(), "b.md").unwrap_err().code, "document_large");
        assert_eq!(LocalFiles.read(home.path(), "none.md").unwrap(), None);
        assert_eq!(LocalFiles.bytes(home.path(), "a.md").unwrap(), [0xff, 0xfe]);
    }

    #[tokio::test]
    async fn changes_are_reported_even_in_new_folders() {
        let home = folder();
        let (tx, mut rx) = tokio::sync::mpsc::channel(1);
        let mut watch = LocalFiles.watch(home.path(), tx).unwrap();
        let limit = Duration::from_secs(5);
        fs::create_dir(home.path().join("new")).unwrap();
        tokio::time::timeout(limit, rx.recv()).await.unwrap().unwrap();
        watch.refresh();
        while rx.try_recv().is_ok() {}
        fs::write(home.path().join("new/a.md"), "x").unwrap();
        tokio::time::timeout(limit, rx.recv()).await.unwrap().unwrap();
    }
}
