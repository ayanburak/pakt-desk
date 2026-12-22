/**
 * file: ui/features/document/view.tsx
 * importable: yes
 *
 * description: One open file with its state, its editor and the actions on selected text.
 */

import { lazy, Suspense, useEffect, useMemo, useReducer, useState } from "react";
import { type Listen, toError } from "../../shared/core";
import { onLeave } from "../../shared/leave";
import { Problem } from "../../shared/problem";
import { text } from "../../shared/text";
import { OpenDocument } from "./document";
import type { Selection } from "./editor";
import { kindOf } from "./kind";
import { Picture } from "./picture";

// The editor is the largest part of the page and the window opens without it.
const Editor = lazy(() => import("./editor"));
const Conflict = lazy(() => import("./conflict"));

type Props = {
  project: string;
  path: string;
  listen: Listen;
  onDirty: (path: string, dirty: boolean) => void;
  onAsk: (selection: Selection) => void;
  onSend: (selection: Selection) => void;
  onFollow: (target: string) => void;
};

/** Shows a file the way its kind needs it. It is created again for every path. */
export function DocumentView(props: Props) {
  return kindOf(props.path) === "image" ? <Picture {...props} /> : <TextView {...props} />;
}

function TextView({ project, path, listen, onDirty, onAsk, onSend, onFollow }: Props) {
  const file = useMemo(() => new OpenDocument(project, path), [project, path]);
  const [, redraw] = useReducer((n: number) => n + 1, 0);
  const markdown = kindOf(path) === "markdown";
  const [formatted, setFormatted] = useState(true);
  const [selection, setSelection] = useState<Selection | null>(null);
  const { phase, dirty, conflict, deleted, error } = file.state;

  useEffect(() => {
    file.onState = redraw;
    void file.load();
    const stop = listen((events) => {
      if (events.some((event) => event.about === "documents" && event.project === project)) void file.refresh();
    });
    // Leaving the window or the document must not cost the last second of typing.
    const leave = () => void file.keep();
    addEventListener("blur", leave);
    const done = onLeave(file.keep);
    return () => {
      removeEventListener("blur", leave);
      done();
      stop();
      leave();
      file.onState = () => {};
    };
  }, [file, listen, project]);

  useEffect(() => onDirty(path, dirty), [onDirty, path, dirty]);

  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      const key = event.key.toLowerCase();
      if (!(event.ctrlKey || event.metaKey)) return;
      if (key === "s") {
        event.preventDefault();
        // A table cell writes itself to the text when it loses the focus.
        if ((document.activeElement as HTMLElement | null)?.closest("td, th"))
          (document.activeElement as HTMLElement).blur();
        void file.save();
      } else if (event.shiftKey && selection && (key === "k" || key === "l")) {
        event.preventDefault();
        (key === "k" ? onAsk : onSend)(selection);
      }
    };
    addEventListener("keydown", onKeyDown);
    return () => removeEventListener("keydown", onKeyDown);
  }, [file, selection, onAsk, onSend]);

  const pick = (action: (selection: Selection) => void) => {
    if (selection) action(selection);
    setSelection(null);
  };

  if (phase === "loading") return <p className="card soft">{text("documents.loading")}</p>;
  if (phase === "missing") return <p className="card soft">{text("documents.missing")}</p>;
  if (phase === "failed") return <div className="card">{error && <Problem {...toError(error)} />}</div>;
  return (
    <section className="document" aria-label={path}>
      <header className="row">
        <span className="path" title={path}>
          {path}
        </span>
        <small role="status">{text(dirty ? "documents.unsaved" : "documents.saved")}</small>
        {!conflict && (
          <>
            {markdown && (
              <button type="button" className="quiet" onClick={() => setFormatted(!formatted)}>
                {text(formatted ? "documents.source" : "documents.formatted")}
              </button>
            )}
            <button type="button" disabled={!dirty} title="Ctrl S" onClick={() => void file.save()}>
              {text("documents.save")}
            </button>
          </>
        )}
      </header>
      {error && <Problem {...error} onClose={file.dismiss} />}
      {deleted && (
        <p className="problem" role="alert">
          {text("documents.deleted")}
        </p>
      )}
      <Suspense fallback={<p className="card soft">{text("documents.loading")}</p>}>
        {conflict ? (
          <Conflict document={file} disk={file.other()} />
        ) : (
          <Editor document={file} formatted={markdown && formatted} onSelect={setSelection} onFollow={onFollow} />
        )}
      </Suspense>
      {selection && !conflict && (
        <div
          className="actions"
          role="toolbar"
          aria-label={text("selection.label")}
          style={{
            left: Math.max(8, Math.min(selection.x, innerWidth - 380)),
            top: Math.min(selection.y, innerHeight - 52),
          }}
          onMouseDown={(event) => event.preventDefault()}
        >
          <button type="button" title="Ctrl Shift K" onClick={() => pick(onAsk)}>
            {text("selection.ask")}
          </button>
          <button type="button" title="Ctrl Shift L" onClick={() => pick(onSend)}>
            {text("selection.send")}
          </button>
        </div>
      )}
    </section>
  );
}
