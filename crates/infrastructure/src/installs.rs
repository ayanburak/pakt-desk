//! file: crates/infrastructure/src/installs.rs
//! importable: yes
//!
//! description: Tells how each AI tool was installed and which official command installs or updates it.

// NOTE: Only an installation of a known kind gets an update command. The own updater of a tool
// could put a second copy beside one that was unpacked by hand.

use crate::program::{locate, version_of};
use application::Failure;
use application::contracts::{Install, Installs};
use async_trait::async_trait;
use domain::Tool;
use serde_json::Value;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use tokio::process::Command;

// The address that names the newest version, the installer and the shell it is written for.
const SOURCES: [(Tool, &str, &str, &str); 3] = [
    (Tool::Codex, "https://registry.npmjs.org/@openai/codex/latest", "https://chatgpt.com/codex/install.sh", "sh"),
    (Tool::Claude, "https://downloads.claude.ai/claude-code-releases/latest", "https://claude.ai/install.sh", "bash"),
    (
        Tool::Antigravity,
        "https://antigravity-cli-auto-updater-974169037036.us-central1.run.app/manifests/linux_amd64.json",
        "https://antigravity.google/cli/install.sh",
        "bash",
    ),
];
// Read from the installers and the documentation. Each installer can also add a line to the profile
// of the shell, which the interface says for all of them.
const PLACES: [(Tool, &[&str]); 3] = [
    (Tool::Codex, &[".local/bin/codex", ".codex/packages/standalone"]),
    (Tool::Claude, &[".local/bin/claude", ".local/share/claude", ".claude/downloads"]),
    (Tool::Antigravity, &[".local/bin/agy", ".cache/antigravity"]),
];
const PACKAGES: [(Tool, &str); 2] = [(Tool::Codex, "@openai/codex"), (Tool::Claude, "@anthropic-ai/claude-code")];

/// The tools as they are installed on this computer.
pub struct LocalInstalls {
    pub home: PathBuf,
    /// The programs the adapters start.
    pub programs: HashMap<Tool, String>,
}

#[async_trait]
impl Installs for LocalInstalls {
    fn install(&self, tool: Tool) -> Install {
        let program = self.programs.get(&tool).and_then(|name| locate(name)).filter(|p| p.is_file());
        let Some(program) = program else {
            let (_, _, script, shell) = source(tool);
            // Without pipefail a failed download would look like a success.
            let command = format!("script=$(curl -fsSL {script}) && printf '%s\\n' \"$script\" | {shell}");
            let places = PLACES.iter().filter(|p| p.0 == tool).flat_map(|p| p.1).map(|p| self.home.join(p).display().to_string()).collect();
            return Install { path: None, command: Some(command), places };
        };
        let real = program.canonicalize().unwrap_or_else(|_| program.clone());
        Install { command: update(tool, &program, &real, &self.home), path: Some(real.display().to_string()), places: Vec::new() }
    }

    async fn latest(&self, tool: Tool) -> Result<String, Failure> {
        let failed = |e: String| Failure::safe("setup_no_version", e);
        let mut command = Command::new("curl");
        command.args(["-fsSL", "--max-time", "15", source(tool).1]).stdin(Stdio::null()).kill_on_drop(true);
        let output = command.output().await.map_err(|e| failed(e.to_string()))?;
        let text = String::from_utf8_lossy(&output.stdout);
        let named = serde_json::from_str::<Value>(&text).ok().and_then(|v| v["version"].as_str().map(String::from));
        let found = version_of(&named.unwrap_or_else(|| text.trim().into()));
        let sound = output.status.success() && found.len() < 40 && found.starts_with(|c: char| c.is_ascii_digit());
        if sound { Ok(found) } else { Err(failed(String::from_utf8_lossy(&output.stderr).trim().into())) }
    }
}

fn source(tool: Tool) -> (Tool, &'static str, &'static str, &'static str) {
    SOURCES.into_iter().find(|s| s.0 == tool).expect("every tool has a source")
}

fn update(tool: Tool, program: &Path, real: &Path, home: &Path) -> Option<String> {
    let package = PACKAGES.iter().find(|p| p.0 == tool).map(|p| p.1);
    if let Some(package) = package.filter(|p| real.to_string_lossy().contains(&format!("node_modules/{p}/"))) {
        return Some(format!("npm install -g {package}@latest"));
    }
    let own = match tool {
        Tool::Claude => real.starts_with(home.join(".local/share/claude/versions")),
        Tool::Codex => real.to_string_lossy().contains("/packages/standalone/"),
        Tool::Antigravity => real == home.join(".local/bin/agy"),
    };
    own.then(|| format!("'{}' update", program.display().to_string().replace('\'', "'\\''")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_known_kind_of_installation_can_be_updated() {
        let home = Path::new("/h");
        let ask = |tool, real: &str| update(tool, Path::new("/h/.local/bin/x"), Path::new(real), home);
        assert_eq!(ask(Tool::Claude, "/h/.local/share/claude/versions/2.1").unwrap(), "'/h/.local/bin/x' update");
        assert_eq!(ask(Tool::Codex, "/n/lib/node_modules/@openai/codex/bin/codex.js").unwrap(), "npm install -g @openai/codex@latest");
        assert_eq!(ask(Tool::Codex, "/h/Apps/codex/bin/codex"), None, "it was unpacked by hand");
        assert_eq!(ask(Tool::Antigravity, "/usr/bin/agy"), None);
    }
}
