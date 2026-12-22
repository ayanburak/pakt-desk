/**
 * file: ui/features/document/conflict.tsx
 * importable: yes
 *
 * description: Shows unsaved text beside the changed file and lets the user decide.
 */

import { MergeView } from "@codemirror/merge";
import { EditorState } from "@codemirror/state";
import { EditorView } from "@codemirror/view";
import { useEffect, useRef } from "react";
import { text } from "../../shared/text";
import type { OpenDocument } from "./document";
import { base } from "./editor";

/** Compares both texts. The left side can be edited until it is right. */
export default function Conflict({ document: file, disk }: { document: OpenDocument; disk: string }) {
  const box = useRef<HTMLDivElement>(null);
  const view = useRef<MergeView | null>(null);

  useEffect(() => {
    const merge = new MergeView({
      parent: box.current as HTMLElement,
      a: {
        doc: file.text,
        extensions: [
          base(file.path),
          EditorView.contentAttributes.of({ "aria-label": text("documents.editor") }),
          // The merged text is unsaved work like any other and gets the same protection.
          EditorView.updateListener.of((update) => {
            if (update.docChanged) file.edit(update.state.doc.toString());
          }),
        ],
      },
      b: { doc: disk, extensions: [base(file.path), EditorState.readOnly.of(true)] },
      revertControls: "b-to-a",
      renderRevertControl: () => {
        const button = document.createElement("button");
        button.type = "button";
        button.textContent = "←";
        button.title = text("conflict.take");
        button.setAttribute("aria-label", text("conflict.take"));
        return button;
      },
      collapseUnchanged: { margin: 3, minSize: 6 },
    });
    view.current = merge;
    return () => merge.destroy();
  }, [file, disk]);

  return (
    <div className="conflict">
      <section role="alert">
        <strong>{text("conflict.title")}</strong>
        <p>{text("conflict.text")}</p>
        <div className="row">
          <button
            type="button"
            className="primary"
            onClick={() => void file.settle(view.current?.a.state.doc.toString() ?? file.text)}
          >
            {text("conflict.mine")}
          </button>
          <button type="button" onClick={() => void file.settle(disk)}>
            {text("conflict.disk")}
          </button>
        </div>
      </section>
      <div className="compare" ref={box} />
    </div>
  );
}
