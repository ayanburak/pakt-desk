/**
 * file: ui/features/document/document.ts
 * importable: yes
 *
 * Create it with a project and a path, call load once and pass every edit to edit.
 *
 * description: Keeps one open document in step with the disk and protects unsaved text.
 */

// NOTE: Every contact with the core waits in one queue. A reload can therefore never fall into
// the middle of a save and mistake its result for a change by someone else.

import type { DiskText, ErrorInfo } from "../../shared/contract";
import { ask, toError } from "../../shared/core";
import { type Ending, endingOf, toEditor, toFile } from "./endings";

// After a crash at most the edits of this time are missing.
const DRAFT_DELAY = 1000;

export type DocumentState = {
  phase: "loading" | "open" | "missing" | "failed";
  /** True when the text differs from the disk. */
  dirty: boolean;
  /** The other text when the disk changed under unsaved edits. */
  conflict: DiskText | null;
  /** The file was deleted while it held unsaved edits. */
  deleted: boolean;
  error: ErrorInfo | null;
};

export class OpenDocument {
  state: DocumentState = { phase: "loading", dirty: false, conflict: null, deleted: false, error: null };
  /** The current text the way the editor holds it. */
  text = "";
  /** Set by the editor, receives text that came from outside. */
  onText: (text: string) => void = () => {};
  onState: () => void = () => {};
  private disk: DiskText | null = null;
  private ending: Ending = "\n";
  private queue: Promise<unknown> = Promise.resolve();
  private timer: ReturnType<typeof setTimeout> | null = null;

  constructor(
    readonly project: string,
    readonly path: string,
  ) {}

  load = () => this.run(() => this.read(true));
  /** Looks at the disk again after a change was reported. */
  refresh = () => this.run(() => this.read(false));

  edit(text: string) {
    this.text = text;
    const dirty = this.raw() !== (this.disk?.text ?? null);
    if (dirty !== this.state.dirty) this.set({ dirty });
    this.timer ??= setTimeout(() => void this.keep(), DRAFT_DELAY);
  }

  /** Writes the draft now. Called before the document leaves the screen. */
  keep = () => {
    if (!this.timer) return this.queue;
    clearTimeout(this.timer);
    this.timer = null;
    return this.store();
  };

  private store = () =>
    this.run(async () => {
      const { project, path } = this;
      if (this.state.dirty)
        await ask("done", { method: "save_draft", project, path, text: this.raw(), base: this.disk?.version ?? null });
      else await ask("done", { method: "drop_draft", project, path });
    });

  save = () =>
    this.run(async () => {
      if (!this.state.dirty || this.state.conflict) return;
      const { project, path } = this;
      const text = this.raw();
      try {
        const { version } = await ask("saved", {
          method: "save_document",
          project,
          path,
          text,
          base: this.disk?.version ?? null,
        });
        this.disk = { text, version };
        // Typing goes on during a save. The core dropped the draft, so newer text needs a new one.
        const dirty = this.raw() !== text;
        this.set({ dirty, deleted: false, error: null });
        if (dirty) this.timer ??= setTimeout(() => void this.keep(), DRAFT_DELAY);
      } catch (problem) {
        if (toError(problem).code !== "document_changed") throw problem;
        await this.read(false);
      }
    });

  /** Ends a conflict with the given text and saves it unless it is the one on disk. */
  settle(text: string) {
    const { conflict } = this.state;
    if (!conflict) return Promise.resolve();
    this.disk = conflict;
    this.ending = endingOf(conflict.text);
    this.text = text;
    this.onText(text);
    this.set({ conflict: null, dirty: this.raw() !== conflict.text });
    return this.state.dirty ? this.save() : this.store();
  }

  /** The disk side of a conflict the way the editor shows it. */
  other = () => (this.state.conflict ? toEditor(this.state.conflict.text, endingOf(this.state.conflict.text)) : "");

  dismiss = () => this.set({ error: null });

  private async read(first: boolean): Promise<void> {
    const { project, path } = this;
    const { disk, draft } = await ask("document", { method: "open_document", project, path });
    if (first) {
      const raw = draft?.text ?? disk?.text;
      if (raw === undefined) return this.set({ phase: "missing" });
      this.ending = endingOf(raw);
      this.text = toEditor(raw, this.ending);
      const moved = draft !== null && draft.base !== (disk?.version ?? null);
      this.disk = moved && disk ? { text: "", version: draft.base ?? "" } : disk;
      return this.set({ phase: "open", dirty: draft !== null, conflict: moved ? disk : null, deleted: moved && !disk });
    }
    if (this.state.phase === "missing" && disk) return this.read(true);
    if (this.state.phase !== "open" || disk?.version === this.disk?.version) return;
    if (this.state.dirty && disk?.text !== this.raw()) {
      if (disk) return this.set({ conflict: disk, deleted: false });
      this.disk = null;
      return this.set({ conflict: null, deleted: true });
    }
    this.disk = disk;
    if (!disk) return this.set({ phase: "missing" });
    this.ending = endingOf(disk.text);
    this.text = toEditor(disk.text, this.ending);
    this.onText(this.text);
    this.set({ dirty: false, conflict: null, deleted: false });
  }

  private raw = () => toFile(this.text, this.ending);

  private set(change: Partial<DocumentState>) {
    this.state = { ...this.state, ...change };
    this.onState();
  }

  private run(work: () => Promise<unknown>) {
    this.queue = this.queue.then(work).catch((problem) => {
      this.set({ error: toError(problem), phase: this.state.phase === "loading" ? "failed" : this.state.phase });
    });
    return this.queue;
  }
}
