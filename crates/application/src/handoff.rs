//! file: crates/application/src/handoff.rs
//! importable: inside the crate
//!
//! description: Describes a task for the next agent and lets that agent check it before it takes over.

// NOTE: The incoming agent starts without the right to change anything and has to end its check
// with an agreed line. Only that line gives it the task. An answer without it counts as a failed
// check, a polite sentence is no proof.
//
// NOTE: The running commands are listed before the incoming agent starts, because its own
// processes carry the tag of the session as well.

use crate::contracts::{Access, AgentEvent, AgentLink, OpenRequest, TurnEnd};
use crate::jobs::job_of;
use crate::runner::{Order, Tools, leftovers};
use crate::{Failure, new_id};
use domain::{Account, AccountId, AccountOrder, Body, Checkpoint, Decision, Entry, EntryId, Leftover, Progress, Session};
use std::sync::Arc;
use tokio::sync::mpsc::{Receiver, WeakSender};
use tokio::time::{Duration, interval, timeout};

const LIMIT: Duration = Duration::from_secs(600);
const LOOK: Duration = Duration::from_secs(5);
const MESSAGES: usize = 30;
const STEPS: usize = 60;
const SHORT: usize = 300;
const LONG: usize = 4000;

const READY: &str = "HANDOFF READY";
const BLOCKED: &str = "HANDOFF BLOCKED";

// --- Checkpoint ---

/// Collects what the next agent has to know from the steps of a session.
pub(crate) fn checkpoint(entries: &[Entry], running: &[Leftover]) -> Checkpoint {
    let mut found = Checkpoint { running: running.iter().map(|l| l.command.clone()).collect(), ..Checkpoint::default() };
    for entry in entries {
        match &entry.body {
            Body::User { text, .. } => found.messages.push(text.clone()),
            Body::Agent { text: Some(text), .. } => found.answer = Some(end(text, LONG)),
            Body::Command { command, progress, exit_code, .. } => {
                let job = job_of(entry).map(|id| format!(", job {id}")).unwrap_or_default();
                if !job.is_empty() && *progress == Progress::Running {
                    found.running.push(format!("{}{job}", start(command, SHORT)));
                    continue;
                }
                let code = exit_code.map(|c| format!(" with exit code {c}")).unwrap_or_default();
                found.commands.push(format!("{}{code}{job}: {}", outcome(*progress), start(command, SHORT)));
            }
            Body::Files { paths, progress: Progress::Completed | Progress::Unknown, .. } => {
                for path in paths.iter().filter(|p| !found.files.contains(p)).cloned().collect::<Vec<_>>() {
                    found.files.push(path);
                }
            }
            _ => {}
        }
    }
    let last = found.messages.len().saturating_sub(1);
    for message in &mut found.messages[..last] {
        *message = start(message, LONG);
    }
    found.messages.drain(..found.messages.len().saturating_sub(MESSAGES));
    found.commands.drain(..found.commands.len().saturating_sub(STEPS));
    found
}

fn outcome(progress: Progress) -> &'static str {
    match progress {
        Progress::Completed => "completed",
        Progress::Failed => "failed",
        Progress::Declined => "declined by the user and never run",
        Progress::Waiting | Progress::Running | Progress::Unknown => "outcome unknown",
    }
}

fn start(text: &str, limit: usize) -> String {
    text.chars().take(limit).collect()
}

fn end(text: &str, limit: usize) -> String {
    let all = text.chars().count();
    text.chars().skip(all.saturating_sub(limit)).collect()
}

/// Asks the incoming agent to check the state of the task.
pub(crate) fn brief(checkpoint: &Checkpoint) -> String {
    let list = |title: &str, items: &[String]| {
        if items.is_empty() { String::new() } else { format!("\n## {title}\n\n{}\n", items.iter().map(|i| format!("- {i}")).collect::<Vec<_>>().join("\n")) }
    };
    let (latest, earlier) = checkpoint.messages.split_last().map_or((String::new(), &[][..]), |(last, rest)| (last.clone(), rest));
    let answer = checkpoint.answer.as_ref().map(|a| format!("\n## Last answer of the previous agent\n\n{a}\n")).unwrap_or_default();
    format!(
        "You are taking over a task from another agent in this folder. This message is only a check, you cannot change anything yet. \
The next message gives you control.\n\
{}\n## Latest message of the user, word for word\n\n{latest}\n{answer}{}{}{}\n\
## Your check\n\n\
Compare this record with the actual files. A step with an unknown outcome may or may not have happened, find out which. \
Do not start, repeat or change anything. When the record names a job, look at it with the tool list_jobs. Answer in the language of the user with a short summary of what is done and what is left. \
End with a line that contains only {READY} when you can continue safely, or {BLOCKED}: and the reason when you cannot.",
        list("Earlier messages of the user", earlier),
        list("Commands of the previous agent", &checkpoint.commands),
        list("Files it changed", &checkpoint.files),
        list("Commands that are still running", &checkpoint.running),
    )
}

/// Gives the task to an agent that has checked it.
pub(crate) const TAKE_OVER: &str = "You now have control of the task. Continue with the latest message of the user from where the work stopped. \
Do not repeat a command that already completed, and do not start a command again that is still running.";

/// Continues a task with the same account after its limit has started over.
pub(crate) fn resume(checkpoint: &Checkpoint) -> String {
    let latest = checkpoint.messages.last().cloned().unwrap_or_default();
    format!(
        "The usage limit interrupted your work and has started over. First check what finished or changed meanwhile, then continue from where you stopped. \
Do not repeat a command that already completed. The latest message of the user was, word for word:\n\n{latest}"
    )
}

// --- Transfer ---

pub(crate) enum Target {
    One(AccountId),
    Best { order: AccountOrder, other_tools: bool },
}

pub(crate) struct Transfer {
    pub tools: Arc<Tools>,
    pub session: Session,
    pub folder: String,
    pub entries: Vec<Entry>,
    pub target: Target,
    pub inbox: WeakSender<Order>,
}

/// The result of a check that succeeded.
pub(crate) struct Handed {
    pub account: Account,
    pub source: String,
    pub summary: String,
    /// Commands the previous agent left running.
    pub running: Vec<Leftover>,
}

impl Transfer {
    /// Finds an account and lets its agent check the task. The previous agent is not touched.
    pub async fn run(self) -> Result<Handed, Failure> {
        let accounts = &self.tools.accounts;
        let candidates = match &self.target {
            Target::One(id) => vec![accounts.get(id)?],
            Target::Best { order, other_tools } => accounts.free(&self.session, *order, *other_tools).await?,
        };
        let running = leftovers(self.tools.clone(), self.session.clone()).await;
        let brief = brief(&checkpoint(&self.entries, &running));
        let mut problem = Failure::safe("handoff_no_account", "every other account is used up or cannot tell its limits");
        for account in candidates {
            if let Some(inbox) = self.inbox.upgrade() {
                let _ = inbox.send(Order::Passing(account.name.clone())).await;
            }
            match timeout(LIMIT, self.check(&account, &brief)).await {
                Ok(Ok((source, summary))) => return Ok(Handed { account, source, summary, running }),
                // The agent looked at the task and found a reason, another one would find it as well.
                Ok(Err(failure)) if failure.code == "handoff_blocked" => return Err(failure),
                Ok(Err(failure)) => problem = failure,
                Err(_) => problem = Failure::safe("agent_silent", "the check took too long"),
            }
            tracing::warn!(session = %self.session.id, %problem, "an account could not take over");
        }
        Err(problem)
    }

    async fn check(&self, account: &Account, brief: &str) -> Result<(String, String), Failure> {
        let adapter = self.tools.adapter(account.tool)?;
        if !adapter.checks_safely() {
            return Err(Failure::safe("handoff_unsupported", "this tool cannot be kept from changing files"));
        }
        let pass = self.tools.keys.give(&self.session.id, Access::ReadOnly);
        let request = OpenRequest {
            session: self.session.id.clone(),
            home: Some(account.home.clone()),
            folder: self.folder.clone(),
            source: None,
            name: new_id(),
            approvals: self.session.approvals,
            kind: self.session.kind,
            access: Access::ReadOnly,
            checked: false,
            bridge: pass.bridge(self.session.kind),
        };
        let connection = adapter.open(request).await?;
        let (link, mut events) = (connection.link, connection.events);
        let id = EntryId(new_id());
        let sent = link.send(&id, brief);
        tokio::pin!(sent);
        let (mut waiting, mut said) = (true, String::new());
        loop {
            tokio::select! {
                result = &mut sent, if waiting => {
                    result?;
                    waiting = false;
                }
                event = events.recv() => match event {
                    Some(AgentEvent::TextFinished { text, .. }) => said = text,
                    Some(AgentEvent::ApprovalAsked { request, .. }) => link.answer(&request, Decision::Declined).await?,
                    Some(AgentEvent::TurnEnded(TurnEnd::Completed)) => return verdict(&said).map(|summary| (connection.source, summary)),
                    Some(AgentEvent::TurnEnded(TurnEnd::Failed { code, detail })) => return Err(Failure::safe(code, detail)),
                    Some(AgentEvent::TurnEnded(TurnEnd::Interrupted)) => return Err(Failure::safe("agent_closed", "the check was interrupted")),
                    Some(AgentEvent::Closed { detail }) => return Err(Failure::safe("agent_closed", detail)),
                    None => return Err(Failure::safe("agent_closed", "")),
                    Some(_) => {}
                },
            }
        }
    }
}

fn verdict(answer: &str) -> Result<String, Failure> {
    let (summary, last) = answer.trim_end().rsplit_once('\n').unwrap_or(("", answer.trim_end()));
    let last = last.trim().trim_matches(['*', '`', '.']);
    if last == READY {
        return Ok(summary.trim().into());
    }
    let reason = last.strip_prefix(BLOCKED).map_or_else(|| end(answer, LONG), |r| r.trim_start_matches(':').trim().into());
    Err(Failure::safe("handoff_blocked", reason))
}

/// Keeps the previous agent until its commands have ended. Closing it could end them with it.
pub(crate) async fn hold(link: Arc<dyn AgentLink>, mut events: Option<Receiver<AgentEvent>>, tools: Arc<Tools>, session: Session, running: Vec<Leftover>) {
    let mut clock = interval(LOOK);
    loop {
        tokio::select! {
            // The output has to be read, a tool that cannot write would stop.
            event = crate::runner::next(&mut events) => if event.is_none() { break },
            _ = clock.tick() => {
                let now = leftovers(tools.clone(), session.clone()).await;
                if !now.iter().any(|l| running.contains(l)) {
                    break;
                }
            }
        }
    }
    drop(link);
}

#[cfg(test)]
mod tests {
    use super::*;
    use domain::Delivery;

    fn entry(body: Body) -> Entry {
        Entry { id: EntryId(new_id()), source: None, body }
    }

    #[test]
    fn the_latest_message_is_passed_on_word_for_word() {
        let long = format!("Şunu yap: {}\n  \"son\" ✓", "x".repeat(LONG * 2));
        let user = |text: &str| entry(Body::User { text: text.into(), delivery: Delivery::Delivered });
        let command = |progress| entry(Body::Command { command: "make".into(), output: String::new(), progress, exit_code: None });
        let entries = [user(&long), command(Progress::Completed), command(Progress::Unknown), user(&long)];
        let found = checkpoint(&entries, &[Leftover { pid: 1, born: 1, command: "sleep 9".into() }]);
        assert_eq!((found.messages[0].chars().count(), &found.messages[1]), (LONG, &long));
        let text = brief(&found);
        assert!(text.contains(&long) && text.contains("- completed: make") && text.contains("- outcome unknown: make") && text.contains("- sleep 9"));
    }

    #[test]
    fn only_the_agreed_line_gives_control() {
        assert_eq!(verdict("Yarısı bitti.\n\n**HANDOFF READY**\n").unwrap(), "Yarısı bitti.");
        assert_eq!(verdict("Dosya yok.\nHANDOFF BLOCKED: plan.md is missing").unwrap_err().detail, "plan.md is missing");
        for unclear in ["", "I am ready.", "HANDOFF READY\nBut one more thing", "Is it HANDOFF READY"] {
            assert_eq!(verdict(unclear).unwrap_err().code, "handoff_blocked");
        }
    }
}
