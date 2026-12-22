import { EditorView } from "@codemirror/view";
import { afterEach, expect, test } from "vitest";
import { base } from "./editor";
import { preview } from "./preview";

// The test page has no layout, the editor only needs an answer.
Range.prototype.getClientRects = () => [new DOMRect()] as unknown as DOMRectList;

let editor: EditorView;
afterEach(() => editor.destroy());

function show(doc: string) {
  editor = new EditorView({ doc, extensions: [base("a.md"), preview], parent: document.body });
  return editor;
}
const press = (cell: HTMLElement, key: string, ctrlKey = false) => {
  const event = new KeyboardEvent("keydown", { key, ctrlKey, bubbles: true, cancelable: true });
  cell.dispatchEvent(event);
  return event;
};

// In the trial this erased the whole document.
test("select all inside a table cell stays inside the cell", () => {
  const source = "before\n\n| a | b |\n|---|---|\n| one | two |\n\nafter";
  const cell = show(source).dom.querySelector("td") as HTMLElement;
  expect(press(cell, "a", true).defaultPrevented).toBe(true);
  expect(getSelection()?.toString()).toBe("one");
  expect(editor.state.selection.main.empty).toBe(true);
  cell.textContent = "new | text";
  cell.dispatchEvent(new FocusEvent("blur"));
  expect(editor.state.doc.toString()).toBe(source.replace("one", "new \\| text"));
});

test("a task box changes only its own mark", () => {
  const source = "text\n\n* [ ] one\n* [x] two\n";
  const box = show(source).dom.querySelectorAll<HTMLInputElement>("input")[1];
  box?.dispatchEvent(new MouseEvent("mousedown", { bubbles: true, cancelable: true }));
  expect(editor.state.doc.toString()).toBe(source.replace("[x]", "[ ]"));
});

test("settings at the top are not drawn as a heading", () => {
  const dom = show("---\ntitle: x\n---\n\n# Real\n").dom;
  expect(dom.querySelector(".md-h2")).toBeNull();
  expect(dom.querySelector(".md-h1")?.textContent).toContain("Real");
});

// Version 6.44.4 of the editor library never came back from this.
test("typing in a line directly above a table arrives", async () => {
  const dom = show("above\n| a |\n|---|\n| 1 |\n").dom;
  editor.dispatch({ changes: { from: 5, insert: "\n" } });
  const line = dom.querySelectorAll(".cm-line")[1] as HTMLElement;
  line.replaceChildren("typed");
  await new Promise((resolve) => setTimeout(resolve, 50));
  expect(editor.state.doc.line(2).text).toBe("typed");
});

test("tables follow edits elsewhere and appear as soon as they are complete", async () => {
  const dom = show("one\n\n| a |\n|---|\n| 1 |\n\nend\n").dom;
  editor.dispatch({ changes: { from: 0, insert: "more " } });
  const cell = dom.querySelector("td") as HTMLElement;
  cell.textContent = "2";
  cell.dispatchEvent(new FocusEvent("blur"));
  expect(editor.state.doc.toString()).toBe("more one\n\n| a |\n|---|\n| 2 |\n\nend\n");
  editor.dispatch({ changes: { from: editor.state.doc.length, insert: "\n| b |\n|---|\n" } });
  expect(dom.querySelectorAll("table")).toHaveLength(2);
  // A code fence above turns the table back into text, which no single line reveals.
  editor.dispatch({ changes: { from: 0, insert: "```\n" } });
  await new Promise((resolve) => setTimeout(resolve, 400));
  expect(dom.querySelectorAll("table")).toHaveLength(0);
});
