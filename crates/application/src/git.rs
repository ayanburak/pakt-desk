//! file: crates/application/src/git.rs
//! importable: yes
//!
//! description: Shows the repository of an open project.

// NOTE: Git runs programs that a repository names in its settings. Only a trusted project gets
// this far, the same rule that applies to agents.

use crate::contracts::{Commit, FileChange, GitStatus, Patch, Repository, Side};
use crate::{Failure, Workspace};
use domain::ProjectId;
use std::path::Path;
use std::sync::Arc;

/// Entry point for everything a client can see of a repository.
pub struct Git {
    workspace: Arc<Workspace>,
    repository: Arc<dyn Repository>,
}

impl Git {
    pub fn new(workspace: Arc<Workspace>, repository: Arc<dyn Repository>) -> Self {
        Git { workspace, repository }
    }

    pub async fn status(&self, project: &ProjectId) -> Result<Option<GitStatus>, Failure> {
        self.work(project, |git, root| git.status(root)).await
    }

    pub async fn log(&self, project: &ProjectId, skip: usize) -> Result<Vec<Commit>, Failure> {
        self.work(project, move |git, root| git.log(root, skip)).await
    }

    pub async fn changes(&self, project: &ProjectId, commit: String) -> Result<Vec<FileChange>, Failure> {
        self.work(project, move |git, root| git.changes(root, &commit)).await
    }

    pub async fn diff(&self, project: &ProjectId, path: String, side: Side) -> Result<Patch, Failure> {
        self.work(project, move |git, root| git.diff(root, &path, &side)).await
    }

    // Git can take long in a large repository, so it never runs on the shared threads.
    async fn work<T: Send + 'static>(
        &self,
        project: &ProjectId,
        task: impl FnOnce(&dyn Repository, &Path) -> Result<T, Failure> + Send + 'static,
    ) -> Result<T, Failure> {
        let project = self.workspace.trusted(project)?;
        let repository = self.repository.clone();
        tokio::task::spawn_blocking(move || task(&*repository, Path::new(&project.path))).await.map_err(|e| Failure::new("git_failed", e))?
    }
}
