//! file: crates/infrastructure/src/accounts.rs
//! importable: yes
//!
//! description: Finds the settings folders of AI tools in the home of the user.

// NOTE: A second account usually lives in a folder with a number or a name after the usual one.
// Only the presence of a file is checked, its content is never read.

use application::contracts::AccountFinder;
use domain::Tool;
use std::fs;
use std::path::PathBuf;

// The usual folder, and entries of which one proves that the tool has used it.
const SETUPS: [(Tool, &str, &[&str]); 3] = [
    (Tool::Codex, ".codex", &["auth.json", "config.toml"]),
    (Tool::Claude, ".claude", &[".credentials.json", "projects"]),
    (Tool::Antigravity, ".gemini", &["antigravity-cli", "antigravity"]),
];

/// Looks for setups directly below one folder.
pub struct LocalAccounts {
    pub home: PathBuf,
}

impl AccountFinder for LocalAccounts {
    fn find(&self) -> Vec<(Tool, String)> {
        let mut names: Vec<String> = fs::read_dir(&self.home).into_iter().flatten().flatten().filter_map(|f| f.file_name().into_string().ok()).collect();
        names.sort();
        let mut found = Vec::new();
        for (tool, usual, proofs) in SETUPS {
            // Antigravity cannot be pointed to another folder.
            let more = |name: &str| tool != Tool::Antigravity && name.strip_prefix(usual).is_some_and(|rest| rest.starts_with('-'));
            for name in names.iter().filter(|n| *n == usual || more(n)) {
                let home = self.home.join(name);
                if proofs.iter().any(|p| home.join(p).exists()) {
                    found.extend(home.to_str().map(|h| (tool, h.to_owned())));
                }
            }
        }
        found
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_used_setups_are_found() {
        let folder = tempfile::tempdir().unwrap();
        for path in [".codex-2", ".codex", ".codexbar", ".claude/projects", ".claude-empty", ".gemini/antigravity-cli"] {
            fs::create_dir_all(folder.path().join(path)).unwrap();
        }
        for path in [".codex-2/auth.json", ".codex/config.toml", ".codexbar/auth.json", ".claude.json"] {
            fs::write(folder.path().join(path), "").unwrap();
        }
        let found = LocalAccounts { home: folder.path().into() }.find();
        let names: Vec<_> = found.iter().map(|(tool, home)| (*tool, home.rsplit('/').next().unwrap())).collect();
        assert_eq!(names, [(Tool::Codex, ".codex"), (Tool::Codex, ".codex-2"), (Tool::Claude, ".claude"), (Tool::Antigravity, ".gemini")]);
    }
}
