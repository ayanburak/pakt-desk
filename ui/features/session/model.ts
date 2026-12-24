/**
 * file: ui/features/session/model.ts
 * importable: yes
 *
 * description: Builds the visible state of a session from a view and the events after it.
 */

// NOTE: An event is applied only when it follows the last one. A gap marks the model as broken
// and the session is loaded again, so a lost event can never stay unnoticed.

import type { Cursor, Entry, Fill, Leftover, Response, SessionEvent, SessionState } from "../../shared/contract";

export type Tool = { name: string; failed: boolean };

export type Model = {
  session: string;
  cursor: Cursor;
  state: SessionState;
  entries: Entry[];
  leftovers: Leftover[];
  /** Missing until the tool has reported it. */
  fill: Fill | null;
  tools: Tool[];
  broken: boolean;
};

type Attached = Extract<Response, { type: "attached" }>;

/** Starts a model from the answer to an attach request, or brings the old one up to date. */
export function begin(session: string, reply: Attached, old: Model | null): Model {
  const base: Model | null = reply.view
    ? { session, cursor: reply.cursor, ...reply.view, tools: [], broken: false }
    : old && { ...old, broken: false };
  if (!base) throw new Error("the core sent no view to a new client");
  return apply(base, reply.missed);
}

/** Returns the last answer of the agent once its turn is over. */
export function lastAnswer({ state, entries }: Model): string | null {
  if (state !== "ready") return null;
  const last = entries.findLast(({ body }) => body.kind === "agent" && body.text !== null);
  return last?.body.kind === "agent" ? last.body.text : null;
}

/** Applies events in order and returns a new model. Unchanged entries keep their identity. */
export function apply(model: Model, events: SessionEvent[]): Model {
  const next = { ...model, entries: [...model.entries] };
  for (const { session, seq, change } of events) {
    if (session !== model.session || next.broken) continue;
    if (change.type === "lost") {
      next.broken = true;
      continue;
    }
    // Events sent before the view was made are already part of it.
    if (seq <= next.cursor.seq) continue;
    if (seq !== next.cursor.seq + 1) {
      next.broken = true;
      continue;
    }
    next.cursor = { ...next.cursor, seq };
    if (change.type === "state") next.state = change.state;
    else if (change.type === "leftovers") next.leftovers = change.leftovers;
    else if (change.type === "filled") next.fill = change.fill;
    else if (change.type === "tool") {
      const others = next.tools.filter((tool) => tool.name !== change.name);
      next.tools =
        change.status === "ready" ? others : [...others, { name: change.name, failed: change.status === "failed" }];
    } else {
      const id = change.type === "entry" ? change.entry.id : change.entry;
      const at = next.entries.findLastIndex((entry) => entry.id === id);
      const old = next.entries[at];
      if (change.type === "entry") {
        if (old) next.entries[at] = change.entry;
        else next.entries.push(change.entry);
      } else if (old) next.entries[at] = grow(old, change.text);
    }
  }
  return next;
}

function grow(entry: Entry, more: string): Entry {
  const { body } = entry;
  if (body.kind === "agent") return { ...entry, body: { ...body, text: (body.text ?? "") + more } };
  if (body.kind === "command") return { ...entry, body: { ...body, output: body.output + more } };
  return entry;
}
