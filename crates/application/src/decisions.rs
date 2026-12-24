//! file: crates/application/src/decisions.rs
//! importable: yes
//!
//! Agents propose, only the user approves. An approved text goes into a Markdown document.
//!
//! description: Keeps the decisions of a project and writes the approved ones into its documents.

// NOTE: The document is the authority for the wording. The record keeps where it came from and
// notices when somebody changed the text afterwards.
//
// NOTE: The file is written before the record. A crash in between leaves a proposal whose text is
// already in the document, and approving it again finds the text and adds nothing.

use crate::contracts::{ProjectFiles, RulingStore};
use crate::news::{About, News};
use crate::{Failure, Workspace, new_id};
use domain::{Project, ProjectId, Ruling, RulingId, RulingState, Session, SessionId};
use std::path::Path;
use std::sync::{Arc, Mutex};

/// What an agent hands in.
pub struct Proposal {
    pub title: String,
    pub wording: String,
    pub document: String,
    pub reason: Option<String>,
    pub replaces: Option<RulingId>,
}

/// The words of the user a proposal rests on. The core reads them from the conversation itself.
pub struct Said {
    pub session: Session,
    pub response: String,
    pub question: Option<String>,
}

/// The answer of the user. The text may differ from the proposed one.
pub enum Verdict {
    Approve { title: String, wording: String, document: String },
    Reject,
}

/// A decision and whether its document still holds the approved text.
pub struct Listed {
    pub ruling: Ruling,
    pub intact: bool,
}

/// Entry point for everything a client or an agent can do with decisions.
pub struct Decisions {
    workspace: Arc<Workspace>,
    files: Arc<dyn ProjectFiles>,
    store: Arc<dyn RulingStore>,
    news: News,
    // Two answers at the same time would read the same old state.
    turn: Arc<Mutex<()>>,
}

impl Decisions {
    pub fn new(workspace: Arc<Workspace>, files: Arc<dyn ProjectFiles>, store: Arc<dyn RulingStore>, news: News) -> Self {
        Decisions { workspace, files, store, news, turn: Arc::default() }
    }

    /// Lists every decision, the newest first.
    pub async fn list(&self, project: &ProjectId) -> Result<Vec<Listed>, Failure> {
        self.work(project, |files, store, project| {
            let root = Path::new(&project.path);
            let list = store.rulings(&project.id)?.into_iter().map(|ruling| {
                let read = || files.read(root, &ruling.document).ok().flatten();
                let intact = ruling.state != RulingState::Active || read().is_some_and(|disk| find(&disk.text, &ruling).is_some());
                Listed { ruling, intact }
            });
            Ok(list.collect())
        })
        .await
    }

    /// Stores a proposal, which has no effect until the user approves it.
    pub async fn propose(&self, said: Said, proposal: Proposal) -> Result<Ruling, Failure> {
        let Said { session, response, question } = said;
        let project = session.project.clone();
        let (title, wording, document) = checked(&proposal.title, &proposal.wording, &proposal.document)?;
        let reason = proposal.reason.filter(|r| !r.trim().is_empty());
        let session: SessionId = session.id;
        let ruling = Ruling {
            id: RulingId(new_id()),
            project: project.clone(),
            session,
            title,
            wording,
            document,
            response,
            question,
            reason,
            replaces: proposal.replaces,
            state: RulingState::Proposed,
        };
        let done = self
            .work(&project, move |_, store, project| {
                if let Some(old) = &ruling.replaces {
                    active(&store.rulings(&project.id)?, old)?;
                }
                store.save_rulings(&project.id, std::slice::from_ref(&ruling))?;
                Ok(ruling)
            })
            .await?;
        self.news.tell(&project, About::Decisions);
        Ok(done)
    }

    /// Follows the answer of the user to a proposal.
    pub async fn settle(&self, project: &ProjectId, id: RulingId, verdict: Verdict) -> Result<(), Failure> {
        let turn = self.turn.clone();
        self.work(project, move |files, store, project| {
            let _turn = turn.lock().unwrap();
            let all = store.rulings(&project.id)?;
            let mut ruling = all.iter().find(|r| r.id == id).cloned().ok_or_else(unknown)?;
            let to = if matches!(verdict, Verdict::Reject) { RulingState::Rejected } else { RulingState::Active };
            if !ruling.state.allows(to) {
                return Err(Failure::safe("decision_settled", "the proposal was already answered"));
            }
            ruling.state = to;
            let Verdict::Approve { title, wording, document } = verdict else {
                return store.save_rulings(&project.id, &[ruling]);
            };
            (ruling.title, ruling.wording, ruling.document) = checked(&title, &wording, &document)?;
            let old = ruling.replaces.as_ref().map(|old| active(&all, old)).transpose()?;
            if let Some(old) = &old
                && old.document != ruling.document
            {
                return Err(Failure::safe("decision_other_document", "a replacement stays in the document of the old decision"));
            }
            write(files, Path::new(&project.path), &ruling, old.as_ref())?;
            let mut changed = vec![ruling];
            changed.extend(old.map(|old| Ruling { state: RulingState::Superseded, ..old }));
            store.save_rulings(&project.id, &changed)
        })
        .await?;
        self.news.tell(project, About::Decisions);
        Ok(())
    }

    async fn work<T: Send + 'static>(
        &self,
        project: &ProjectId,
        task: impl FnOnce(&dyn ProjectFiles, &dyn RulingStore, Project) -> Result<T, Failure> + Send + 'static,
    ) -> Result<T, Failure> {
        let project = self.workspace.trusted(project)?;
        let (files, store) = (self.files.clone(), self.store.clone());
        tokio::task::spawn_blocking(move || task(&*files, &*store, project)).await.map_err(|e| Failure::new("document_failed", e))?
    }
}

fn unknown() -> Failure {
    Failure::safe("decision_unknown", "no such decision")
}

fn active(all: &[Ruling], id: &RulingId) -> Result<Ruling, Failure> {
    let found = all.iter().find(|r| r.id == *id).ok_or_else(unknown)?;
    if found.state == RulingState::Active { Ok(found.clone()) } else { Err(Failure::safe("decision_not_active", "only an active decision can be replaced")) }
}

// A title is one line, otherwise it would leave its heading.
fn checked(title: &str, wording: &str, document: &str) -> Result<(String, String, String), Failure> {
    let title = title.split_whitespace().collect::<Vec<_>>().join(" ");
    let (wording, document) = (wording.replace("\r\n", "\n").trim().to_owned(), document.trim().to_owned());
    if title.is_empty() || wording.is_empty() {
        return Err(Failure::safe("decision_empty", "a decision needs a title and a text"));
    }
    if !document.to_lowercase().ends_with(".md") {
        return Err(Failure::safe("decision_no_document", "the document has to be a Markdown file inside the project"));
    }
    Ok((title, wording, document))
}

// --- Document ---

// Finds the approved text as a whole section, in the line endings of the file.
fn find(text: &str, ruling: &Ruling) -> Option<(usize, usize)> {
    let section = fitting(text, ruling.section());
    let section = section.trim_end();
    text.match_indices(section).map(|(at, _)| (at, at + section.len())).find(|(at, end)| {
        let (before, after) = (&text[..*at], text[*end..].trim_start());
        (before.is_empty() || before.ends_with('\n')) && (after.is_empty() || (after.starts_with('#') && text[*end..].starts_with(['\r', '\n'])))
    })
}

fn fitting(text: &str, section: String) -> String {
    if text.contains("\r\n") { section.replace('\n', "\r\n") } else { section }
}

fn write(files: &dyn ProjectFiles, root: &Path, ruling: &Ruling, old: Option<&Ruling>) -> Result<(), Failure> {
    let disk = files.read(root, &ruling.document)?;
    let text = disk.as_ref().map_or("", |disk| &disk.text);
    if find(text, ruling).is_some() {
        return Ok(());
    }
    let section = fitting(text, ruling.section());
    let new = match old {
        Some(old) => {
            let (from, to) = find(text, old).ok_or_else(|| Failure::safe("decision_text_changed", "the document no longer holds the approved text"))?;
            format!("{}{}{}", &text[..from], section.trim_end(), &text[to..])
        }
        None if text.trim().is_empty() => section,
        None => format!("{}{}{section}", text.trim_end(), fitting(text, "\n\n".into())),
    };
    files.write(root, &ruling.document, &new, disk.as_ref().map(|disk| disk.version.as_str())).map(drop)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ruling(title: &str, wording: &str) -> Ruling {
        Ruling {
            id: RulingId(title.into()),
            project: ProjectId("p".into()),
            session: SessionId("s".into()),
            title: title.into(),
            wording: wording.into(),
            document: "a.md".into(),
            response: String::new(),
            question: None,
            reason: None,
            replaces: None,
            state: RulingState::Active,
        }
    }

    #[test]
    fn a_changed_or_longer_section_is_not_the_approved_one() {
        let rule = ruling("Dil", "Belgeler Türkçe.");
        assert!(find("# A\n\n## Dil\n\nBelgeler Türkçe.\n\n## B\n", &rule).is_some());
        assert!(find("## Dil\r\n\r\nBelgeler Türkçe.\r\n", &rule).is_some());
        for text in ["## Dil\n\nBelgeler Türkçe. Bazıları değil.\n", "## Dil\n\nBelgeler Türkçe.\n\nBir istisna var.\n", "### Dil\n\nBelgeler Türkçe.\n"]
        {
            assert!(find(text, &rule).is_none(), "{text}");
        }
    }

    #[test]
    fn a_decision_needs_a_text_and_a_markdown_document() {
        assert_eq!(checked(" a\nb ", " x \n", "d.md").unwrap(), ("a b".into(), "x".into(), "d.md".into()));
        assert_eq!(checked("a", " ", "d.md").unwrap_err().code, "decision_empty");
        assert_eq!(checked("a", "x", "d.rs").unwrap_err().code, "decision_no_document");
    }
}
