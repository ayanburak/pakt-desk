/**
 * file: ui/features/setup/file.tsx
 * importable: yes
 *
 * description: Changes a file of an AI tool. The difference and the accounts it reaches come before saving.
 */

import { defaultKeymap, history, historyKeymap } from "@codemirror/commands";
import { MergeView } from "@codemirror/merge";
import { EditorState, type Extension } from "@codemirror/state";
import { drawSelection, EditorView, keymap } from "@codemirror/view";
import { useEffect, useRef, useState } from "react";
import { language, text } from "../../shared/text";
import { isChanged, type Work } from "./setup";

const DATE = new Intl.DateTimeFormat(language, { dateStyle: "medium", timeStyle: "short" });

// The separator keeps mixed line endings intact.
const BASE: Extension = [
  EditorState.lineSeparator.of("\n"),
  EditorView.lineWrapping,
  drawSelection(),
  history(),
  keymap.of([...defaultKeymap, ...historyKeymap]),
];

type Props = { work: Work; onWork: (work: Work | null) => void; onSave: (work: Work) => Promise<void> };

/** Shows the text first and its changes after that. */
export function FileWork({ work, onWork, onSave }: Props) {
  const [saving, setSaving] = useState(false);
  const { file, review } = work;
  const save = async () => {
    setSaving(true);
    await onSave(work);
    setSaving(false);
  };
  return (
    <section className="change" aria-label={file.path}>
      <header>
        <strong className="path">{file.path}</strong>
        <p>{text("setup.reach", { accounts: file.reach.join(", ") })}</p>
        {work.text.includes('"[hidden ') && <p className="soft">{text("setup.hidden")}</p>}
        <div className="row">
          {review ? (
            <>
              <button
                type="button"
                className="primary"
                disabled={saving || !isChanged(work)}
                onClick={() => void save()}
              >
                {text("setup.save")}
              </button>
              <button type="button" disabled={saving} onClick={() => onWork({ ...work, review: false })}>
                {text("setup.edit")}
              </button>
            </>
          ) : (
            <button
              type="button"
              className="primary"
              disabled={!isChanged(work)}
              onClick={() => onWork({ ...work, review: true })}
            >
              {text("setup.review")}
            </button>
          )}
          <button type="button" className="quiet" disabled={saving} onClick={() => onWork(null)}>
            {text(isChanged(work) ? "setup.discard" : "setup.back")}
          </button>
        </div>
        {review && <small>{text("setup.later")}</small>}
      </header>
      {review ? (
        <Compare before={file.disk?.text ?? ""} after={work.text} />
      ) : (
        <Editor key={file.path} start={work.text} onChange={(changed) => onWork({ ...work, text: changed })} />
      )}
      {file.edits.length > 0 && (
        <details className="past">
          <summary>{text("setup.history", { count: String(file.edits.length) })}</summary>
          <ul>
            {file.edits.map((edit) => (
              <li key={edit.at} className="row">
                <span>{DATE.format(new Date(edit.at))}</span>
                <button type="button" onClick={() => onWork({ ...work, text: edit.old, review: true })}>
                  {text("setup.restore")}
                </button>
              </li>
            ))}
          </ul>
        </details>
      )}
    </section>
  );
}

function Editor({ start, onChange }: { start: string; onChange: (text: string) => void }) {
  const box = useRef<HTMLDivElement>(null);
  const begin = useRef(start);
  const change = useRef(onChange);
  change.current = onChange;
  useEffect(() => {
    const view = new EditorView({
      parent: box.current as HTMLElement,
      doc: begin.current,
      extensions: [
        BASE,
        EditorView.contentAttributes.of({ "aria-label": text("documents.editor") }),
        EditorView.updateListener.of((update) => {
          if (update.docChanged) change.current(update.state.doc.toString());
        }),
      ],
    });
    return () => view.destroy();
  }, []);
  return <div className="text" ref={box} />;
}

function Compare({ before, after }: { before: string; after: string }) {
  const box = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const words = EditorState.phrases.of({ "$ unchanged lines": text("setup.unchanged") });
    const extensions = [BASE, words, EditorState.readOnly.of(true)];
    const merge = new MergeView({
      parent: box.current as HTMLElement,
      a: { doc: before, extensions },
      b: { doc: after, extensions },
      collapseUnchanged: { margin: 3, minSize: 6 },
    });
    return () => merge.destroy();
  }, [before, after]);
  return (
    <>
      <div className="sides">
        <small>{text("setup.before")}</small>
        <small>{text("setup.after")}</small>
      </div>
      <div className="compare" ref={box} />
    </>
  );
}
