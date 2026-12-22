/**
 * file: ui/features/document/editor.tsx
 * importable: yes
 *
 * description: The text editor of a file, formatted for Markdown and coloured for code.
 */

import { defaultKeymap, history, historyField, historyKeymap, indentWithTab } from "@codemirror/commands";
import { markdown, markdownLanguage } from "@codemirror/lang-markdown";
import { bracketMatching, indentUnit, LanguageDescription, syntaxHighlighting, syntaxTree } from "@codemirror/language";
import { languages } from "@codemirror/language-data";
import { diff } from "@codemirror/merge";
import { Compartment, EditorState, type Extension, Prec, Transaction } from "@codemirror/state";
import { drawSelection, EditorView, keymap, lineNumbers } from "@codemirror/view";
import { classHighlighter } from "@lezer/highlight";
import { useEffect, useRef } from "react";
import { text } from "../../shared/text";
import type { OpenDocument } from "./document";
import { kindOf } from "./kind";
import { keepPlace, placeOf } from "./places";
import { preview } from "./preview";

/** Selected text and the place right below its end. */
export type Selection = { text: string; x: number; y: number };

type Props = {
  document: OpenDocument;
  formatted: boolean;
  onSelect: (selection: Selection | null) => void;
  onFollow: (target: string) => void;
};

/** Settings shared by every view of a file. The separator keeps mixed line endings intact. */
export const base = (path: string): Extension => [
  EditorState.lineSeparator.of("\n"),
  EditorView.lineWrapping,
  drawSelection(),
  history(),
  kindOf(path) === "markdown" ? markdown({ base: markdownLanguage }) : [],
  keymap.of([...defaultKeymap, ...historyKeymap]),
];

const FIELDS = { history: historyField };

// A code file keeps the indentation it already uses.
function indentOf(text: string): string {
  const found = /^(\t| {2,8})\S/m.exec(text)?.[1];
  return found ?? "  ";
}

function code(file: OpenDocument): Extension {
  return [
    lineNumbers(),
    bracketMatching(),
    syntaxHighlighting(classHighlighter),
    indentUnit.of(indentOf(file.text)),
    EditorState.tabSize.of(4),
    keymap.of([indentWithTab]),
    EditorView.editorAttributes.of({ class: "code" }),
  ];
}

/** Edits a file. It is created again for every file, never for a new text. */
export default function Editor({ document: file, formatted, onSelect, onFollow }: Props) {
  const box = useRef<HTMLDivElement>(null);
  const view = useRef<EditorView | null>(null);
  const mode = useRef(new Compartment());
  const calls = useRef({ onSelect, onFollow });
  calls.current = { onSelect, onFollow };
  const first = useRef(formatted);

  useEffect(() => {
    const report = (editor: EditorView) => {
      const { from, to, empty } = editor.state.selection.main;
      const place = empty ? null : (editor.coordsAtPos(to) ?? editor.coordsAtPos(from));
      calls.current.onSelect(place && { text: editor.state.sliceDoc(from, to), x: place.left, y: place.bottom + 6 });
    };
    const language = new Compartment();
    const isCode = kindOf(file.path) !== "markdown";
    const config = {
      extensions: [
        base(file.path),
        isCode ? [code(file), language.of([])] : Prec.high(keymap.of([wrap("Mod-b", "**"), wrap("Mod-i", "*")])),
        mode.current.of(first.current ? preview : []),
        EditorView.contentAttributes.of({ "aria-label": text("documents.editor"), spellcheck: "false" }),
        EditorView.updateListener.of((update) => {
          if (update.docChanged && !update.transactions.some((t) => t.annotation(Transaction.remote)))
            file.edit(update.state.doc.toString());
          // Positions can be read only after the update has reached the page.
          if (update.selectionSet || update.docChanged) update.view.requestMeasure({ read: () => report(update.view) });
        }),
        EditorView.domEventHandlers({
          scroll: () => calls.current.onSelect(null),
          mousedown: (event, editor) => {
            const at = event.ctrlKey || event.metaKey ? editor.posAtCoords(event) : null;
            const target = at === null ? null : linkAt(editor.state, at);
            if (target) calls.current.onFollow(target);
            return target !== null;
          },
        }),
      ],
    };
    const place = placeOf<ReturnType<EditorView["scrollSnapshot"]>>(file);
    const editor = new EditorView({
      parent: box.current as HTMLElement,
      state: place
        ? EditorState.fromJSON(place.state, config, FIELDS)
        : EditorState.create({ doc: file.text, ...config }),
      scrollTo: place?.scroll,
    });
    view.current = editor;
    let gone = false;
    // Each language is a file of its own and loads when it is needed.
    const known = isCode ? LanguageDescription.matchFilename(languages, file.path.replace(/^.*\//, "")) : null;
    known?.load().then(
      (support) => !gone && editor.dispatch({ effects: language.reconfigure(support) }),
      (problem) => console.error("the language could not be loaded", problem),
    );
    // Only the differing parts are replaced, so the cursor and the scroll position stay.
    file.onText = (next) => {
      const changes = diff(editor.state.doc.toString(), next).map((c) => ({
        from: c.fromA,
        to: c.toA,
        insert: next.slice(c.fromB, c.toB),
      }));
      editor.dispatch({ changes, annotations: [Transaction.remote.of(true), Transaction.addToHistory.of(false)] });
    };
    editor.focus();
    return () => {
      gone = true;
      file.onText = () => {};
      keepPlace(file, { state: editor.state.toJSON(FIELDS), scroll: editor.scrollSnapshot() });
      editor.destroy();
    };
  }, [file]);

  useEffect(() => {
    view.current?.dispatch({ effects: mode.current.reconfigure(formatted ? preview : []) });
  }, [formatted]);

  return <div className="editor" ref={box} />;
}

// Puts a mark around the selection or removes the one that is there.
function wrap(key: string, mark: string) {
  return {
    key,
    run: ({ state, dispatch }: EditorView) => {
      const { from, to } = state.selection.main;
      const [before, after] = [from - mark.length, to + mark.length];
      const marked = before >= 0 && state.sliceDoc(before, from) === mark && state.sliceDoc(to, after) === mark;
      dispatch(
        state.update({
          changes: marked
            ? [
                { from: before, to: from },
                { from: to, to: after },
              ]
            : [
                { from, insert: mark },
                { from: to, insert: mark },
              ],
          selection: marked
            ? { anchor: before, head: to - mark.length }
            : { anchor: from + mark.length, head: to + mark.length },
        }),
      );
      return true;
    },
  };
}

function linkAt(state: EditorState, at: number): string | null {
  for (let node = syntaxTree(state).resolveInner(at, 0); ; ) {
    const url = node.name === "URL" ? node : node.name === "Link" ? node.getChild("URL") : null;
    if (url) return state.sliceDoc(url.from, url.to);
    if (!node.parent) return null;
    node = node.parent;
  }
}
