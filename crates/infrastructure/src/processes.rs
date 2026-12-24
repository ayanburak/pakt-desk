//! file: crates/infrastructure/src/processes.rs
//! importable: yes
//!
//! description: Finds and ends processes on Linux through the proc file system.

// XXX: A command that clears its environment loses the tag and is not found. Codex starts its
// MCP servers that way, which conveniently keeps them out of the list.

use crate::jobs::JOB;
use application::contracts::{ProcessHost, TaggedProcess};
use async_trait::async_trait;
use domain::{Leftover, SessionId, Tool};
use rustix::process::{Pid, Signal, kill_process};
use std::fs;
use std::time::Duration;
use tokio::process::Command;
use tokio::time::sleep;

/// Name of the environment variable that carries the session ID into every command.
pub const TAG: &str = "DESK_SESSION";

// Only names of variables are kept, so the tool is part of the name.
const TOOLS: [(Tool, &str); 3] = [(Tool::Codex, "DESK_BY_CODEX"), (Tool::Claude, "DESK_BY_CLAUDE"), (Tool::Antigravity, "DESK_BY_ANTIGRAVITY")];

/// Marks everything a tool starts for a session, or nothing when it runs without one.
pub(crate) fn tag(command: &mut Command, tool: Tool, session: Option<&str>) {
    command.env_remove(TAG);
    for (other, name) in TOOLS {
        command.env_remove(name);
        if let Some(session) = session.filter(|_| other == tool) {
            command.env(TAG, session).env(name, "1");
        }
    }
}

const STEPS: u32 = 30;
const STEP: Duration = Duration::from_millis(100);

/// Process access for Linux.
pub struct LinuxProcesses;

#[async_trait]
impl ProcessHost for LinuxProcesses {
    fn tagged(&self, session: &SessionId) -> Vec<TaggedProcess> {
        let tag = format!("{TAG}={session}");
        let Ok(folders) = fs::read_dir("/proc") else { return Vec::new() };
        folders.flatten().filter_map(|f| f.file_name().to_str()?.parse().ok()).filter_map(|pid| read(pid, tag.as_bytes())).collect()
    }

    async fn terminate(&self, processes: &[Leftover]) {
        signal(processes, Signal::TERM);
        for _ in 0..STEPS {
            if !processes.iter().any(alive) {
                return;
            }
            sleep(STEP).await;
        }
        signal(processes, Signal::KILL);
        sleep(STEP).await;
    }
}

// The identity is checked right before the signal, the ID may belong to someone else by now.
fn signal(processes: &[Leftover], signal: Signal) {
    for process in processes.iter().filter(|p| alive(p)) {
        if let Some(pid) = Pid::from_raw(process.pid as i32) {
            let _ = kill_process(pid, signal);
        }
    }
}

fn alive(process: &Leftover) -> bool {
    born(process.pid) == Some(process.born)
}

// The start time is the twenty-second field. The name before it may contain spaces and brackets,
// so counting starts after the last bracket. A finished process that nobody collected is gone.
pub(crate) fn born(pid: u32) -> Option<u64> {
    let stat = fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    let mut fields = stat.rsplit_once(')')?.1.split_whitespace();
    if fields.next()? == "Z" { None } else { fields.nth(18)?.parse().ok() }
}

fn read(pid: u32, tag: &[u8]) -> Option<TaggedProcess> {
    let environment = fs::read(format!("/proc/{pid}/environ")).ok()?;
    if !environment.split(|b| *b == 0).any(|part| part == tag) {
        return None;
    }
    let name = |part: &[u8]| part.split(|b| *b == b'=').next().map(|n| String::from_utf8_lossy(n).into_owned());
    let line = fs::read(format!("/proc/{pid}/cmdline")).ok()?;
    let variables: Vec<String> = environment.split(|b| *b == 0).filter_map(name).collect();
    Some(TaggedProcess {
        pid,
        born: born(pid)?,
        name: fs::read_to_string(format!("/proc/{pid}/comm")).ok()?.trim_end().into(),
        program: fs::read_link(format!("/proc/{pid}/exe")).ok().map(|p| p.to_string_lossy().into_owned()),
        job: variables.iter().any(|v| v == JOB),
        tool: TOOLS.iter().find(|(_, name)| variables.iter().any(|v| v == name)).map(|(tool, _)| *tool),
        variables,
        command: String::from_utf8_lossy(&line).replace('\0', " ").trim_end().into(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Command;

    // The child is left without a parent that waits, so a zombie must count as ended.
    #[tokio::test]
    async fn finds_a_tagged_command_and_ends_it() {
        let session = SessionId(format!("test-{}", std::process::id()));
        let mut child = Command::new("sleep").arg("30").env(TAG, &session.0).spawn().unwrap();
        // The new process shows the environment of its parent until it has started its program.
        let mut found = Vec::new();
        while found.is_empty() {
            sleep(Duration::from_millis(10)).await;
            found = LinuxProcesses.tagged(&session);
        }
        assert_eq!((found[0].pid, found[0].command.as_str()), (child.id(), "sleep 30"));
        let left = Leftover { pid: found[0].pid, born: found[0].born, command: String::new() };
        LinuxProcesses.terminate(&[Leftover { born: left.born + 1, ..left.clone() }]).await;
        assert!(alive(&left), "a process with another start time must not be touched");
        LinuxProcesses.terminate(std::slice::from_ref(&left)).await;
        assert!(LinuxProcesses.tagged(&session).is_empty());
        child.wait().unwrap();
    }

    #[tokio::test]
    async fn forces_a_command_that_ignores_the_request() {
        let session = SessionId(format!("stubborn-{}", std::process::id()));
        let mut child = Command::new("sh")
            .args(["-c", "trap '' TERM; echo ready; while :; do sleep 0.05; done"])
            .env(TAG, &session.0)
            .stdout(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        let mut line = String::new();
        std::io::BufRead::read_line(&mut std::io::BufReader::new(child.stdout.as_mut().unwrap()), &mut line).unwrap();
        let found = LinuxProcesses.tagged(&session).into_iter().map(|p| Leftover { pid: p.pid, born: p.born, command: p.command }).collect::<Vec<_>>();
        LinuxProcesses.terminate(&found).await;
        assert!(!alive(&Leftover { pid: child.id(), born: found.iter().find(|p| p.pid == child.id()).unwrap().born, command: String::new() }));
        child.wait().unwrap();
    }
}
