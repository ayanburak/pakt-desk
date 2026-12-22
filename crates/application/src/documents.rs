//! file: crates/application/src/documents.rs
//! importable: yes
//!
//! description: Opens and saves the text files of open projects and keeps unsaved text safe.

// NOTE: The file on disk is the only authority. An edit names the version it began with, so a
// save can tell whether an agent or another program changed the file meanwhile.

use crate::contracts::{DiskText, Draft, DraftStore, ProjectFiles, Watch};
use crate::{Failure, Workspace};
use domain::{Project, ProjectId};
use std::collections::HashSet;
use std::path::Path;
use std::sync::Arc;
use tokio::sync::mpsc::Sender;

/// A document in the list of a project.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Document {
    pub path: String,
    /// True when unsaved text waits for the user.
    pub draft: bool,
}

/// The state of one document. Without disk text the file does not exist.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Opened {
    pub disk: Option<DiskText>,
    pub draft: Option<Draft>,
}

/// Entry point for everything a client can do with a document.
pub struct Documents {
    workspace: Arc<Workspace>,
    files: Arc<dyn ProjectFiles>,
    drafts: Arc<dyn DraftStore>,
}

impl Documents {
    pub fn new(workspace: Arc<Workspace>, files: Arc<dyn ProjectFiles>, drafts: Arc<dyn DraftStore>) -> Self {
        Documents { workspace, files, drafts }
    }

    /// Lists all documents, also those that exist only as unsaved text.
    pub async fn list(&self, project: &ProjectId) -> Result<Vec<Document>, Failure> {
        self.work(project, |files, drafts, project| {
            let waiting = drafts.drafts(&project.id)?;
            let mut paths = files.list(Path::new(&project.path))?;
            let known: HashSet<&String> = paths.iter().collect();
            let new: Vec<String> = waiting.iter().filter(|d| !known.contains(d)).cloned().collect();
            paths.extend(new);
            Ok(paths.into_iter().map(|path| Document { draft: waiting.contains(&path), path }).collect())
        })
        .await
    }

    pub async fn open(&self, project: &ProjectId, path: String) -> Result<Opened, Failure> {
        self.work(project, move |files, drafts, project| {
            let disk = files.read(Path::new(&project.path), &path)?;
            let mut draft = drafts.draft(&project.id, &path)?;
            // A crash can fall between the save and the removal of its draft.
            if draft.is_some() && draft.as_ref().map(|d| &d.text) == disk.as_ref().map(|d| &d.text) {
                drafts.drop_draft(&project.id, &path)?;
                draft = None;
            }
            Ok(Opened { disk, draft })
        })
        .await
    }

    /// Reads a file that is no text, such as an image.
    pub async fn bytes(&self, project: &ProjectId, path: String) -> Result<Vec<u8>, Failure> {
        self.work(project, move |files, _, project| files.bytes(Path::new(&project.path), &path)).await
    }

    /// Writes the text to disk and returns its version.
    ///
    /// base is the version the edit began with, or nothing for a file that does not exist. The
    /// save is refused when the disk holds something else.
    pub async fn save(&self, project: &ProjectId, path: String, text: String, base: Option<String>) -> Result<String, Failure> {
        self.work(project, move |files, drafts, project| {
            let version = files.write(Path::new(&project.path), &path, &text, base.as_deref())?;
            // The text is safe on disk. A draft that stays behind is recognized on opening.
            if let Err(failure) = drafts.drop_draft(&project.id, &path) {
                tracing::warn!(%failure, "a draft could not be removed");
            }
            Ok(version)
        })
        .await
    }

    pub async fn save_draft(&self, project: &ProjectId, path: String, draft: Draft) -> Result<(), Failure> {
        self.work(project, move |_, drafts, project| drafts.save_draft(&project.id, &path, &draft)).await
    }

    pub async fn drop_draft(&self, project: &ProjectId, path: String) -> Result<(), Failure> {
        self.work(project, move |_, drafts, project| drafts.drop_draft(&project.id, &path)).await
    }

    /// Reports changes below the project folder until the result is dropped.
    pub async fn watch(&self, project: &ProjectId, changed: Sender<()>) -> Result<Box<dyn Watch>, Failure> {
        self.work(project, move |files, _, project| files.watch(Path::new(&project.path), changed)).await
    }

    // Disk access can take long on a slow drive, so it never runs on the shared threads.
    async fn work<T: Send + 'static>(
        &self,
        project: &ProjectId,
        task: impl FnOnce(&dyn ProjectFiles, &dyn DraftStore, Project) -> Result<T, Failure> + Send + 'static,
    ) -> Result<T, Failure> {
        let project = self.workspace.get(project)?;
        let (files, drafts) = (self.files.clone(), self.drafts.clone());
        tokio::task::spawn_blocking(move || task(&*files, &*drafts, project)).await.map_err(|e| Failure::new("document_failed", e))?
    }
}
