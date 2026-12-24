//! file: crates/application/src/news.rs
//! importable: yes
//!
//! description: Tells open windows that a list of a project changed without their doing.

// NOTE: News carries no content. A window that misses one is up to date again after the next, and
// it reads every list anew when it opens a project.

use domain::ProjectId;
use tokio::sync::broadcast::{Receiver, Sender, channel};

const QUEUE: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum About {
    Sessions,
    Decisions,
}

/// Sends news to everyone who follows. Copies share the same followers.
#[derive(Clone)]
pub struct News(Sender<(ProjectId, About)>);

impl Default for News {
    fn default() -> Self {
        News(channel(QUEUE).0)
    }
}

impl News {
    // Without a window nobody listens, which is no error.
    pub(crate) fn tell(&self, project: &ProjectId, about: About) {
        let _ = self.0.send((project.clone(), about));
    }

    pub fn follow(&self) -> Receiver<(ProjectId, About)> {
        self.0.subscribe()
    }
}
