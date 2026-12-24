//! file: crates/infrastructure/src/jobs.rs
//! importable: yes
//!
//! LocalJobs starts the core program again with the word job and a folder. That process calls supervise.
//!
//! description: Runs long commands that outlive the agent, the window and the core.

// NOTE: Each job has its own small process that waits for the command and writes down its exit
// code. A restarted core is not the parent of the command and could not ask the system for it.
// Everything about a job is in its folder, so the core finds it again without a record of its own.
//
// XXX: A command that moves itself into another session leaves its group. The job then ends
// before that command, and stopping the job does not reach it.

use crate::processes::{TAG, born};
use application::Failure;
use application::contracts::JobHost;
use domain::{Job, JobState, SessionId};
use rustix::process::{Pid, Signal, kill_process, kill_process_group, test_kill_process_group};
use serde_json::{Value, json};
use std::fs::{self, File};
use std::io::{self, Read, Seek, SeekFrom};
use std::os::unix::process::ExitStatusExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;
use tokio::signal::unix::{SignalKind, signal};
use tokio::time::sleep;

/// Marks the processes of a job. They are shown as a job and not as leftover commands.
pub(crate) const JOB: &str = "DESK_JOB";
const TAIL: u64 = 64 * 1024;
const LOOK: Duration = Duration::from_millis(100);
const PATIENCE: u32 = 50;
const KEPT: Duration = Duration::from_secs(30 * 24 * 60 * 60);

/// Jobs in a folder of this computer.
pub struct LocalJobs {
    folder: PathBuf,
    program: PathBuf,
}

impl LocalJobs {
    /// Takes the folder for the jobs and the program that supervises them. Old results are removed.
    pub fn new(folder: PathBuf, program: PathBuf) -> Self {
        for session in list(&folder) {
            for job in list(&session) {
                let ended = fs::metadata(job.join("exit")).and_then(|m| m.modified()).ok();
                if ended.and_then(|at| at.elapsed().ok()).is_some_and(|age| age > KEPT) {
                    let _ = fs::remove_dir_all(&job);
                }
            }
            // Only an empty folder can be removed this way.
            let _ = fs::remove_dir(&session);
        }
        LocalJobs { folder, program }
    }
}

impl JobHost for LocalJobs {
    fn start(&self, session: &SessionId, id: &str, command: &str, folder: &str) -> Result<(), Failure> {
        let failed = |e: io::Error| Failure::safe("job_not_started", e.to_string());
        let place = self.folder.join(&session.0).join(id);
        fs::create_dir_all(&place).map_err(failed)?;
        fs::write(place.join("job"), json!({ "session": session.0, "command": command, "folder": folder }).to_string()).map_err(failed)?;
        let mut run = Command::new(&self.program);
        run.arg("job").arg(&place).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
        let mut child = run.spawn().map_err(failed)?;
        let owner = format!("{} {}", child.id(), born(child.id()).unwrap_or_default());
        fs::write(place.join("owner"), owner).map_err(failed)?;
        // Collects the process when it ends, otherwise it would stay behind as a zombie.
        std::thread::spawn(move || child.wait());
        Ok(())
    }

    fn list(&self, session: &SessionId) -> Vec<Job> {
        list(&self.folder.join(&session.0)).iter().filter_map(|place| read(place)).collect()
    }

    fn running(&self) -> Vec<SessionId> {
        let busy = |place: &PathBuf| list(place).iter().any(|job| state(job) == JobState::Running);
        list(&self.folder).into_iter().filter(busy).filter_map(|p| Some(SessionId(p.file_name()?.to_str()?.into()))).collect()
    }

    fn stop(&self, session: &SessionId, id: &str) {
        let place = list(&self.folder.join(&session.0)).into_iter().find(|p| p.file_name().is_some_and(|name| name == id));
        if let Some(owner) = place.filter(|p| state(p) == JobState::Running).and_then(|p| owner(&p))
            && let Some(pid) = Pid::from_raw(owner.0 as i32)
        {
            let _ = kill_process(pid, Signal::TERM);
        }
    }
}

fn list(folder: &Path) -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = fs::read_dir(folder).into_iter().flatten().flatten().map(|f| f.path()).collect();
    found.sort_by_key(|p| fs::metadata(p.join("job")).and_then(|m| m.modified()).ok());
    found
}

fn owner(place: &Path) -> Option<(u32, u64)> {
    let text = fs::read_to_string(place.join("owner")).ok()?;
    let (pid, start) = text.split_once(' ')?;
    Some((pid.parse().ok()?, start.parse().ok()?))
}

// The exit code is looked for again after the owner is gone, it writes the code right before.
fn state(place: &Path) -> JobState {
    let ended = || fs::read_to_string(place.join("exit")).ok()?.parse().ok().map(JobState::Finished);
    let alive = || owner(place).filter(|(pid, start)| born(*pid) == Some(*start)).map(|_| JobState::Running);
    ended().or_else(alive).or_else(ended).unwrap_or(JobState::Lost)
}

fn read(place: &Path) -> Option<Job> {
    let job: Value = serde_json::from_str(&fs::read_to_string(place.join("job")).ok()?).ok()?;
    let id = place.file_name()?.to_str()?.into();
    Some(Job { id, command: job["command"].as_str()?.into(), state: state(place), output: tail(&place.join("output")).unwrap_or_default() })
}

fn tail(path: &Path) -> io::Result<String> {
    let mut file = File::open(path)?;
    let size = file.metadata()?.len();
    file.seek(SeekFrom::Start(size.saturating_sub(TAIL)))?;
    let mut bytes = Vec::new();
    file.take(TAIL).read_to_end(&mut bytes)?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

/// Runs the command of a job folder and returns after everything it started has ended.
pub async fn supervise(place: &Path) -> io::Result<()> {
    let job: Value = serde_json::from_str(&fs::read_to_string(place.join("job"))?)?;
    let field = |name: &str| job[name].as_str().unwrap_or_default();
    let output = File::create(place.join("output"))?;
    let mut stop = signal(SignalKind::terminate())?;
    let mut command = tokio::process::Command::new("sh");
    command.args(["-c", field("command")]).current_dir(field("folder")).process_group(0);
    command.env(TAG, field("session")).env(JOB, "1").stdin(Stdio::null()).stdout(output.try_clone()?).stderr(output);
    let code = match command.spawn() {
        Ok(mut child) => {
            let group = child.id().and_then(|id| Pid::from_raw(id as i32));
            let mut code = None;
            let mut asked = 0;
            // Background commands of the shell belong to the job as well.
            while code.is_none() || group.is_some_and(|g| test_kill_process_group(g).is_ok()) {
                tokio::select! {
                    status = child.wait(), if code.is_none() => {
                        let status = status?;
                        code = Some(status.code().unwrap_or_else(|| 128 + status.signal().unwrap_or_default()));
                    }
                    _ = stop.recv() => {
                        asked = asked.max(1);
                        group.map(|g| kill_process_group(g, Signal::TERM));
                    }
                    () = sleep(LOOK) => {
                        asked += u32::from(asked > 0);
                        if asked > PATIENCE {
                            group.map(|g| kill_process_group(g, Signal::KILL));
                        }
                    }
                }
            }
            code.unwrap_or_default()
        }
        Err(error) => {
            fs::write(place.join("output"), error.to_string())?;
            127
        }
    };
    fs::write(place.join("exit.new"), code.to_string())?;
    fs::rename(place.join("exit.new"), place.join("exit"))
}
