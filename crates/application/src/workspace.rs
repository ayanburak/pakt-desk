//! file: crates/application/src/workspace.rs
//! importable: yes
//!
//! description: Opens project folders and remembers which of them the user trusts right now.

// NOTE: Trust lives in memory on purpose. Closing a project forgets it, so the question comes
// back on the next opening.

use crate::contracts::ProjectStore;
use crate::{Failure, new_id};
use domain::{Project, ProjectId};
use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex};

struct Open {
    project: Project,
    trusted: bool,
}

/// Tracks the projects that are open.
pub struct Workspace {
    store: Arc<dyn ProjectStore>,
    open: Mutex<HashMap<ProjectId, Open>>,
}

impl Workspace {
    pub fn new(store: Arc<dyn ProjectStore>) -> Self {
        Workspace { store, open: Mutex::default() }
    }

    /// Opens a folder and tells whether the user already trusted this opening.
    pub fn open(&self, path: &str) -> Result<(Project, bool), Failure> {
        let real = Path::new(path).canonicalize().map_err(|e| Failure::safe("folder_unavailable", e))?;
        if !real.is_dir() {
            return Err(Failure::safe("folder_unavailable", "the path is not a folder"));
        }
        let path = real.to_str().ok_or_else(|| Failure::safe("folder_unavailable", "the path is not valid Unicode"))?;
        let project = self.store.find(path)?.unwrap_or_else(|| Project {
            id: ProjectId(new_id()),
            path: path.into(),
            name: real.file_name().map_or_else(|| path.into(), |n| n.to_string_lossy().into_owned()),
        });
        self.store.save(&project)?;
        let mut open = self.open.lock().unwrap();
        let entry = open.entry(project.id.clone()).or_insert(Open { project: project.clone(), trusted: false });
        Ok((project, entry.trusted))
    }

    pub fn trust(&self, id: &ProjectId) -> Result<(), Failure> {
        self.open.lock().unwrap().get_mut(id).ok_or_else(not_open)?.trusted = true;
        Ok(())
    }

    pub fn close(&self, id: &ProjectId) {
        self.open.lock().unwrap().remove(id);
    }

    /// Returns an open project whether or not it is trusted.
    pub fn get(&self, id: &ProjectId) -> Result<Project, Failure> {
        self.open.lock().unwrap().get(id).map(|o| o.project.clone()).ok_or_else(not_open)
    }

    /// Returns an open project, or an error when the user has not trusted it.
    pub fn trusted(&self, id: &ProjectId) -> Result<Project, Failure> {
        match self.open.lock().unwrap().get(id) {
            Some(o) if o.trusted => Ok(o.project.clone()),
            Some(_) => Err(Failure::safe("project_not_trusted", "agents run only in a trusted project")),
            None => Err(not_open()),
        }
    }

    pub fn recent(&self) -> Result<Vec<Project>, Failure> {
        self.store.recent()
    }

    pub fn opened(&self) -> Vec<ProjectId> {
        self.open.lock().unwrap().keys().cloned().collect()
    }
}

fn not_open() -> Failure {
    Failure::safe("project_not_open", "the project is not open")
}
