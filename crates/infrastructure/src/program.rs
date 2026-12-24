//! file: crates/infrastructure/src/program.rs
//! importable: inside the crate
//!
//! description: Finds an installed AI tool and asks for its version.

use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use tokio::process::Command;
use tokio::time::{Duration, timeout};

const LIMIT: Duration = Duration::from_secs(10);

/// Told to every tool before a side question.
pub(crate) const ASIDE: &str = "This is a separate side question about the material in the message. Answer it from that material and \
your own knowledge. Do not use tools or read files. If more material is needed, say which.";

/// Finds a program the way the system does when it starts one.
pub(crate) fn locate(program: &str) -> Option<PathBuf> {
    if program.contains('/') {
        return Some(program.into());
    }
    std::env::split_paths(&std::env::var_os("PATH")?).map(|f| f.join(program)).find(|p| p.is_file())
}

/// Points a tool to the settings folder of an account through its variable.
///
/// The usual folder is named by leaving the variable out. Claude Code looks for some of its files
/// elsewhere as soon as the variable is there.
pub(crate) fn settle(command: &mut Command, variable: &str, usual: &str, home: Option<&str>) {
    let Some(home) = home else { return };
    let own = std::env::var_os("HOME").is_some_and(|h| Path::new(&h).join(usual) == Path::new(home));
    if own {
        command.env_remove(variable)
    } else {
        command.env(variable, home)
    };
}

/// Returns the version of a program, or nothing when it does not start.
pub(crate) async fn version(program: &str) -> Option<String> {
    let mut command = Command::new(program);
    command.arg("--version").stdin(Stdio::null()).kill_on_drop(true);
    let output = timeout(LIMIT, command.output()).await.ok()?.ok()?;
    output.status.success().then(|| version_of(&String::from_utf8_lossy(&output.stdout)))
}

// The tools surround the number with their name in different ways.
pub(crate) fn version_of(line: &str) -> String {
    let words = line.split_whitespace();
    let found = words.clone().find(|w| w.starts_with(|c: char| c.is_ascii_digit()) && w.contains('.'));
    found.or(words.clone().next()).unwrap_or_default().into()
}

/// Tells whether a process is the tool itself, started from its own file or as a script.
pub(crate) fn is_program(found: Option<&Path>, process: &application::contracts::TaggedProcess) -> bool {
    let Some(found) = found else { return false };
    let real = found.canonicalize().unwrap_or_else(|_| found.into());
    process.program.as_deref().is_some_and(|p| Path::new(p) == real) || process.command.split(' ').take(2).any(|word| Path::new(word) == found)
}

pub(crate) fn text(value: &Value) -> Option<String> {
    value.as_str().map(Into::into)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_version_is_found_beside_any_name() {
        for line in ["codex-cli 0.177.4", "0.177.4 (Codex)", "0.177.4\n"] {
            assert_eq!(version_of(line), "0.177.4");
        }
    }

    #[tokio::test]
    async fn a_missing_program_has_no_version() {
        assert_eq!(version("/nowhere/tool").await, None);
    }
}
