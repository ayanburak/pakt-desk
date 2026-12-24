//! file: crates/application/src/timeline.rs
//! importable: yes
//!
//! A client attaches with the last cursor it saw. It receives either the events it missed or
//! the whole view, and every later event through the receiver.
//!
//! description: The ordered steps of one session and the clients watching them.

// XXX: A client that stops reading is dropped once its queue is full. It is expected to attach
// again, which costs one full view and keeps memory bounded.

use crate::contracts::ToolStatus;
use crate::new_id;
use domain::{Entry, Fill, Leftover, SessionId, SessionState};
use std::collections::VecDeque;
use tokio::sync::mpsc::{Receiver, Sender, channel};

// Enough for a window that reconnects after a short break.
const KEPT: usize = 2048;
// A long answer arrives in thousands of small parts, a slow client gets time to catch up.
const QUEUE: usize = 4096;
const OUTPUT: usize = 64 * 1024;

/// A position in the events of a session.
///
/// stream changes whenever the core restarts, so an old position is never mistaken for a new one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cursor {
    pub stream: String,
    pub seq: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Event {
    pub session: SessionId,
    pub seq: u64,
    pub change: Change,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Change {
    /// A new entry, or a new form of the one with the same ID.
    Entry(Entry),
    /// More text for an answer or more output for a command.
    Text {
        entry: domain::EntryId,
        text: String,
    },
    State(SessionState),
    Leftovers(Vec<Leftover>),
    Filled(Fill),
    Tool {
        name: String,
        status: ToolStatus,
        detail: Option<String>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct View {
    pub state: SessionState,
    pub entries: Vec<Entry>,
    pub leftovers: Vec<Leftover>,
    /// Missing until the tool has reported it since the core started.
    pub fill: Option<Fill>,
}

/// What a client receives when it attaches.
pub struct Attached {
    pub cursor: Cursor,
    /// Missing when the client can catch up with the missed events alone.
    pub view: Option<View>,
    pub missed: Vec<Event>,
    pub events: Receiver<Event>,
}

pub(crate) struct Timeline {
    session: SessionId,
    stream: String,
    seq: u64,
    pub view: View,
    kept: VecDeque<Event>,
    watchers: Vec<Sender<Event>>,
}

impl Timeline {
    pub fn new(session: SessionId, view: View) -> Self {
        Timeline { session, stream: new_id(), seq: 0, view, kept: VecDeque::new(), watchers: Vec::new() }
    }

    // The view is updated before anyone hears about the change, so a client attaching between
    // two events never sees a gap.
    pub fn publish(&mut self, change: Change) {
        match &change {
            Change::Entry(entry) => match self.view.entries.iter_mut().rev().find(|e| e.id == entry.id) {
                Some(old) => *old = entry.clone(),
                None => self.view.entries.push(entry.clone()),
            },
            Change::Text { entry, text } => {
                if let Some(old) = self.view.entries.iter_mut().rev().find(|e| e.id == *entry) {
                    append(&mut old.body, text);
                }
            }
            Change::State(state) => self.view.state = *state,
            Change::Leftovers(list) => self.view.leftovers = list.clone(),
            Change::Filled(fill) => self.view.fill = Some(*fill),
            Change::Tool { .. } => {}
        }
        self.seq += 1;
        let event = Event { session: self.session.clone(), seq: self.seq, change };
        self.watchers.retain(|w| w.try_send(event.clone()).is_ok());
        self.kept.push_back(event);
        if self.kept.len() > KEPT {
            self.kept.pop_front();
        }
    }

    pub fn attach(&mut self, after: Option<Cursor>) -> Attached {
        let (tx, events) = channel(QUEUE);
        self.watchers.push(tx);
        let first = self.kept.front().map_or(self.seq + 1, |e| e.seq);
        let known = after.filter(|c| c.stream == self.stream && c.seq <= self.seq && c.seq + 1 >= first);
        let missed = known.as_ref().map(|c| self.kept.iter().filter(|e| e.seq > c.seq).cloned().collect());
        Attached {
            cursor: Cursor { stream: self.stream.clone(), seq: self.seq },
            view: known.is_none().then(|| self.view.clone()),
            missed: missed.unwrap_or_default(),
            events,
        }
    }
}

// Only an answer and a command grow while they run.
fn append(body: &mut domain::Body, more: &str) {
    match body {
        domain::Body::Agent { text, .. } => text.get_or_insert_default().push_str(more),
        domain::Body::Command { output, .. } => push_tail(output, more),
        _ => {}
    }
}

// A build can print without end, only the last part is useful on screen.
pub(crate) fn push_tail(output: &mut String, more: &str) {
    output.push_str(more);
    if output.len() > OUTPUT {
        let mut cut = output.len() - OUTPUT;
        while !output.is_char_boundary(cut) {
            cut += 1;
        }
        output.drain(..cut);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn timeline() -> Timeline {
        Timeline::new(SessionId("s".into()), View { state: SessionState::Ready, entries: vec![], leftovers: vec![], fill: None })
    }

    fn tool(n: usize) -> Change {
        Change::Tool { name: n.to_string(), status: ToolStatus::Ready, detail: None }
    }

    #[test]
    fn a_returning_client_gets_exactly_what_it_missed() {
        let mut line = timeline();
        line.publish(tool(1));
        let cursor = line.attach(None).cursor;
        line.publish(tool(2));
        line.publish(tool(3));
        let back = line.attach(Some(cursor));
        assert!(back.view.is_none());
        assert_eq!(back.missed.iter().map(|e| e.seq).collect::<Vec<_>>(), [2, 3]);
    }

    #[test]
    fn a_cursor_from_an_earlier_core_gets_the_whole_view() {
        let mut line = timeline();
        line.publish(tool(1));
        let old = Cursor { stream: "earlier".into(), seq: 1 };
        assert!(line.attach(Some(old)).view.is_some());
    }

    #[test]
    fn a_cursor_older_than_the_kept_events_gets_the_whole_view() {
        let mut line = timeline();
        let cursor = line.attach(None).cursor;
        (0..KEPT + 1).for_each(|n| line.publish(tool(n)));
        assert!(line.attach(Some(cursor)).view.is_some());
    }

    #[test]
    fn a_client_that_stops_reading_is_dropped() {
        let mut line = timeline();
        let stuck = line.attach(None);
        (0..QUEUE + 1).for_each(|n| line.publish(tool(n)));
        assert!(line.watchers.is_empty());
        drop(stuck);
    }

    #[test]
    fn long_output_keeps_its_end_and_valid_text() {
        let mut output = String::new();
        push_tail(&mut output, &"ğ".repeat(OUTPUT));
        push_tail(&mut output, "end");
        assert!(output.len() <= OUTPUT && output.ends_with("ğend"));
    }
}
