//! file: crates/application/src/setup.rs
//! importable: yes
//!
//! description: Shows what each account is configured with, changes those files and installs the tools.

// NOTE: A client can only reach files that an account of the user really uses. A change to a
// shared file reaches every account that uses it, so they are named before the change is saved.
//
// NOTE: The earlier text is kept without its secrets. Bringing it back uses the secrets the file
// holds at that moment.

use crate::contracts::{DiskText, Edit, EditStore, Install, Installs, JobHost, Resource, ToolSetup};
use crate::{Accounts, Failure, Sessions, Workspace, new_id};
use domain::{Account, AccountId, Job, JobState, Project, ProjectId, SessionId, Tool};
use std::collections::BTreeSet;
use std::path::Path;
use std::sync::Arc;

// Installations run like the long jobs of a session, under a name no session has.
const PLACE: &str = "setup";

/// A file before a change.
pub struct Opened {
    pub path: String,
    /// The text to start from. It differs from the disk when a switch prepared a change.
    pub text: String,
    /// Missing when the file does not exist yet.
    pub disk: Option<DiskText>,
    /// The names of the accounts that use the file.
    pub reach: Vec<String>,
    pub edits: Vec<Edit>,
}

/// Entry point for the configuration and the installation of the tools.
pub struct Setup {
    pub workspace: Arc<Workspace>,
    pub accounts: Arc<Accounts>,
    pub sessions: Arc<Sessions>,
    pub files: Arc<dyn ToolSetup>,
    pub edits: Arc<dyn EditStore>,
    pub installs: Arc<dyn Installs>,
    pub jobs: Arc<dyn JobHost>,
    /// Installations start here, so they never pick up the settings of a project.
    pub folder: String,
}

impl Setup {
    /// Lists every account with everything it uses in a project.
    pub async fn list(self: &Arc<Self>, project: &ProjectId) -> Result<Vec<(Account, Vec<Resource>)>, Failure> {
        self.work(project, |own, project| own.all(&project)).await
    }

    pub async fn open(self: &Arc<Self>, project: &ProjectId, path: String) -> Result<Opened, Failure> {
        self.work(project, move |own, project| {
            let reach = own.reach(&project, &path)?;
            own.opened(path, reach, |disk| Ok(disk.into()))
        })
        .await
    }

    /// Prepares turning a resource on or off. Nothing changes before the text is saved.
    pub async fn switch(self: &Arc<Self>, project: &ProjectId, account: AccountId, wanted: Wanted, on: bool) -> Result<Opened, Failure> {
        self.work(project, move |own, project| {
            let gone = || Failure::safe("setup_unknown", "the account does not use this");
            let (account, resources) = own.all(&project)?.into_iter().find(|(a, _)| a.id == account).ok_or_else(gone)?;
            let resource = resources.into_iter().find(|r| r.name == wanted.name && r.path == wanted.path && r.switch.is_some()).ok_or_else(gone)?;
            let path = resource.switch.clone().ok_or_else(gone)?;
            let reach = own.reach(&project, &path)?;
            own.opened(path, reach, |disk| own.files.switched(account.tool, &resource, on, disk))
        })
        .await
    }

    /// Saves a text and keeps the one before it.
    pub async fn save(self: &Arc<Self>, project: &ProjectId, path: String, text: String, base: Option<String>) -> Result<(), Failure> {
        self.work(project, move |own, project| {
            own.reach(&project, &path)?;
            let old = own.files.read(&path)?;
            // Kept first. A copy too many does no harm, a missing one would.
            if let Some(old) = old.filter(|old| Some(&old.version) == base.as_ref()) {
                own.edits.save_edit(&path, &old.text)?;
            }
            own.files.write(&path, &text, base.as_deref()).map(drop)
        })
        .await
    }

    pub fn install(&self, tool: Tool) -> Install {
        self.installs.install(tool)
    }

    pub async fn latest(&self, tool: Tool) -> Result<String, Failure> {
        self.installs.latest(tool).await
    }

    /// Runs the command the user has seen. It is refused when it is no longer the same.
    pub fn run(&self, tool: Tool, command: &str) -> Result<(), Failure> {
        if self.installs.install(tool).command.as_deref() != Some(command) {
            return Err(Failure::safe("setup_command_changed", "the installation has changed, look at the command again"));
        }
        if self.sessions.active().iter().any(|s| s.tool == tool) {
            return Err(Failure::safe("setup_tool_busy", "an agent of this tool is working"));
        }
        if self.runs().iter().any(|job| job.state == JobState::Running) {
            return Err(Failure::safe("setup_running", "another installation is running"));
        }
        self.jobs.start(&SessionId(PLACE.into()), &new_id()[..8], command, &self.folder)
    }

    /// Lists the installations of the last weeks, the oldest first.
    pub fn runs(&self) -> Vec<Job> {
        self.jobs.list(&SessionId(PLACE.into()))
    }

    pub fn stop(&self, id: &str) {
        self.jobs.stop(&SessionId(PLACE.into()), id);
    }

    fn all(&self, project: &Project) -> Result<Vec<(Account, Vec<Resource>)>, Failure> {
        let list = |account: Account| (self.files.resources(&account, Some(Path::new(&project.path))), account);
        Ok(self.accounts.list()?.into_iter().map(list).map(|(resources, account)| (account, resources)).collect())
    }

    // Finds the accounts behind a file. A file that nobody uses cannot be opened.
    fn reach(&self, project: &Project, path: &str) -> Result<Vec<String>, Failure> {
        let mut names = BTreeSet::new();
        let mut open = false;
        for (account, resources) in self.all(project)? {
            for resource in resources {
                let source = resource.source.as_deref() == Some(path);
                let switch = resource.switch.as_deref() == Some(path);
                open |= source && resource.editable || switch;
                if source || switch {
                    names.insert(account.name.clone());
                }
            }
        }
        if open { Ok(names.into_iter().collect()) } else { Err(Failure::safe("setup_unknown", "no account uses this file, or it cannot be changed here")) }
    }

    fn opened(&self, path: String, reach: Vec<String>, change: impl FnOnce(&str) -> Result<String, Failure>) -> Result<Opened, Failure> {
        let disk = self.files.read(&path)?;
        let text = change(disk.as_ref().map_or("", |disk| &disk.text))?;
        Ok(Opened { edits: self.edits.edits(&path)?, path, text, disk, reach })
    }

    async fn work<T: Send + 'static>(
        self: &Arc<Self>,
        project: &ProjectId,
        task: impl FnOnce(&Setup, Project) -> Result<T, Failure> + Send + 'static,
    ) -> Result<T, Failure> {
        let (own, project) = (self.clone(), self.workspace.trusted(project)?);
        tokio::task::spawn_blocking(move || task(&own, project)).await.map_err(|e| Failure::new("setup_failed", e))?
    }
}

/// Names one resource of an account.
pub struct Wanted {
    pub name: String,
    pub path: String,
}
