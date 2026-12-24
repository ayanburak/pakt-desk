//! file: crates/application/src/helpers.rs
//! importable: yes
//!
//! description: Lets the agent of a session hand a part of its task to another agent.

// NOTE: The user approves every helper in the conversation of the agent that wants it, whatever
// the settings of the tool allow. A helper cannot start helpers or propose decisions, the text
// it works from was written by an agent and not by the user.
//
// XXX: A helper works in the same folder at the same time as its parent. Nothing keeps the two
// from changing the same file, the task text tells the helper which files are its own.

use crate::contracts::Access;
use crate::decisions::Said;
use crate::news::About;
use crate::runner::{Order, Report};
use crate::sessions::{NewSession, Sessions};
use crate::{Failure, jobs};
use domain::{Account, Progress, Session, SessionId, SessionKind, SessionState};
use std::sync::Arc;
use tokio::time::{Duration, Instant, sleep};

// Tools give up on a call that takes a minute.
const WAIT: Duration = Duration::from_secs(45);
const LOOK: Duration = Duration::from_millis(300);
const WATCH: Duration = Duration::from_secs(1);
// A long report would fill the memory the helper was meant to spare.
const ANSWER: usize = 6000;

/// What the parent learns about a helper.
pub struct Helper {
    pub id: SessionId,
    pub account: String,
    pub state: SessionState,
    /// The last answer once the helper has stopped working.
    pub answer: Option<String>,
}

fn brief(task: &str) -> String {
    format!(
        "Another agent works on a larger task in this folder and gives you one part of it. It does not see your conversation, only your last answer. \
Other agents may change files here at the same time, so touch only what your part needs.\n\n\
## Your part\n\n{task}\n\n\
## Your last answer\n\n\
End with a short summary: what you found or did, which files you changed and what is still open. Keep it below 300 words and leave out long output."
    )
}

impl Sessions {
    /// Lists the accounts a helper can use.
    pub fn helper_accounts(&self, key: &str) -> Result<Vec<Account>, Failure> {
        self.tools.keys.check(key)?;
        self.tools.accounts.list()
    }

    /// Asks the user for a helper on behalf of an agent and starts it.
    pub async fn start_helper(self: &Arc<Self>, key: &str, task: String, account: Option<String>) -> Result<Helper, Failure> {
        let parent = self.leading(key)?;
        if task.trim().is_empty() {
            return Err(Failure::safe("helper_empty", "the helper has no task"));
        }
        let account = self.helper_account(&parent, account.as_deref())?;
        let (tool, id) = account.as_ref().map_or((parent.tool, None), |a| (a.tool, Some(a.id.clone())));
        let name = account.map(|a| a.name).unwrap_or_default();
        self.order(&parent.id, |reply| Order::AskHelper { account: name.clone(), tool, task: task.clone(), reply }).await??;
        let new = NewSession { tool, account: id, approvals: parent.approvals, kind: SessionKind::Helper, origin: None, first: Some(brief(&task)) };
        let title = task.lines().find(|line| !line.trim().is_empty()).unwrap_or_default().trim().to_owned();
        let session = self.create(&parent.project, new, Some(parent.id.clone()), title)?;
        self.news.tell(&parent.project, About::Sessions);
        let (own, parent, id) = (self.clone(), parent.id, session.id.clone());
        let step = move |progress| Order::Helper { session: id.clone(), account: name.clone(), task: task.clone(), progress };
        let helper = session.id.clone();
        // The helper runs from here on, also when its agent no longer waits for this answer.
        tokio::spawn(async move {
            own.post(&parent, step(Progress::Running)).await;
            let progress = own.outcome(&helper).await;
            own.post(&parent, step(progress)).await;
            // The answer is stored, the process of the tool is no longer needed.
            own.post(&helper, Order::Rest).await;
        });
        self.report(session).await
    }

    pub async fn helpers(&self, key: &str) -> Result<Vec<Helper>, Failure> {
        let (parent, _) = self.tools.keys.check(key)?;
        let mut found = Vec::new();
        for session in self.children(&parent) {
            found.push(self.report(session).await?);
        }
        Ok(found)
    }

    /// Returns when the helper has stopped working, or after a while when it still works.
    pub async fn wait_for_helper(&self, key: &str, id: &str) -> Result<Helper, Failure> {
        let session = self.child(key, id)?;
        let end = Instant::now() + WAIT;
        loop {
            let helper = self.report(session.clone()).await?;
            if !helper.state.is_active() || Instant::now() >= end {
                return Ok(helper);
            }
            sleep(LOOK).await;
        }
    }

    pub async fn end_helper(&self, key: &str, id: &str) -> Result<(), Failure> {
        self.changing(key)?;
        self.stop(&self.child(key, id)?.id).await
    }

    /// Finds the message of the user that contains the quoted words.
    pub async fn said(&self, key: &str, quote: String) -> Result<Said, Failure> {
        let session = self.leading(key)?;
        let found = self.order(&session.id, |reply| Order::Said(quote, reply)).await?;
        let (response, question) =
            found.ok_or_else(|| Failure::safe("decision_not_said", "no message of the user contains this quote, copy the words of the user exactly"))?;
        Ok(Said { session, response, question })
    }

    /// Returns the project an agent works in.
    pub fn project_of(&self, key: &str) -> Result<domain::ProjectId, Failure> {
        let (id, _) = self.tools.keys.check(key)?;
        self.open_session(&id).map(|session| session.project)
    }

    // Returns the session of an agent that speaks with the user directly.
    fn leading(&self, key: &str) -> Result<Session, Failure> {
        let (id, access) = self.tools.keys.check(key)?;
        let session = self.open_session(&id)?;
        if session.kind != SessionKind::Lead || access != Access::Normal {
            return Err(Failure::safe("helper_not_allowed", "only the lead agent can do this"));
        }
        Ok(session)
    }

    // The agent names an account the way the user did. Without a name the helper uses its own.
    fn helper_account(&self, parent: &Session, name: Option<&str>) -> Result<Option<Account>, Failure> {
        let Some(name) = name.map(str::trim).filter(|name| !name.is_empty()) else {
            return parent.account.as_ref().map(|id| self.tools.accounts.get(id)).transpose();
        };
        let mut found = self.tools.accounts.list()?.into_iter().filter(|a| a.name.to_lowercase() == name.to_lowercase());
        match (found.next(), found.next()) {
            (Some(account), None) => Ok(Some(account)),
            (Some(_), Some(_)) => Err(Failure::safe("account_unknown", "two accounts have this name")),
            _ => Err(Failure::safe("account_unknown", "no account has this name, list_accounts shows them")),
        }
    }

    fn child(&self, key: &str, id: &str) -> Result<Session, Failure> {
        let (parent, _) = self.tools.keys.check(key)?;
        self.children(&parent).into_iter().find(|s| s.id.0 == id).ok_or_else(|| Failure::safe("helper_unknown", "this session has no such helper"))
    }

    async fn report(&self, session: Session) -> Result<Helper, Failure> {
        let account = session.account.as_ref().and_then(|id| self.tools.accounts.get(id).ok()).map(|a| a.name).unwrap_or_default();
        let Report { state, answer } = self.order(&session.id, Order::Report).await?;
        let answer = answer.filter(|_| !state.is_active()).map(|text| jobs::shorten(&text, ANSWER));
        Ok(Helper { id: session.id, account, state, answer })
    }

    // Waits until the helper has ended its task. A used up account is only a pause.
    async fn outcome(&self, id: &SessionId) -> Progress {
        loop {
            match self.order(id, Order::Report).await {
                Ok(report) => match report.state {
                    SessionState::Ready | SessionState::Ended => return Progress::Completed,
                    SessionState::Interrupted => return Progress::Declined,
                    SessionState::Failed => return Progress::Failed,
                    _ => {}
                },
                Err(_) => return Progress::Unknown,
            }
            sleep(WATCH).await;
        }
    }
}
