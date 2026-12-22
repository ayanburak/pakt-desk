/**
 * file: experiments/01-shell/ui/preview.js
 * importable: yes
 *
 * Add preview to a CodeMirror editor that already uses the Markdown language.
 *
 * description: Shows Markdown formatted while the source stays the only copy of the document.
 */

// NOTE: Marks such as stars and hashes are hidden and come back on the line that holds the
// cursor. A table becomes a real table, and leaving a cell writes only that cell to the source.
//
// TODO: Images, footnotes, mathematics and nested tables are still shown as source.

import { syntaxTree, ensureSyntaxTree } from "@codemirror/language";
import { RangeSetBuilder, StateField } from "@codemirror/state";
import { Decoration, EditorView, ViewPlugin, WidgetType } from "@codemirror/view";

const hide = Decoration.replace({});
const style = (name) => Decoration.mark({ class: name });
const INLINE = { StrongEmphasis: "b", Emphasis: "i", Strikethrough: "s", InlineCode: "c", Link: "l" };
const MARKS = new Set(["HeaderMark", "EmphasisMark", "StrikethroughMark", "CodeMark", "LinkMark", "URL", "QuoteMark"]);

class Dot extends WidgetType {
  eq() { return true; }
  toDOM() {
    const el = document.createElement("span");
    el.className = "dot";
    return el;
  }
}

class Task extends WidgetType {
  constructor(on, at) { super(); this.on = on; this.at = at; }
  eq(other) { return other.on === this.on && other.at === this.at; }
  toDOM(view) {
    const el = document.createElement("input");
    el.type = "checkbox";
    el.checked = this.on;
    el.onmousedown = (e) => {
      e.preventDefault();
      view.dispatch({ changes: { from: this.at + 1, to: this.at + 2, insert: this.on ? " " : "x" } });
    };
    return el;
  }
  ignoreEvent() { return true; }
}

// Cells keep their distance from the table start, positions stay right when text above changes.
class Table extends WidgetType {
  constructor(text, rows) { super(); this.text = text; this.rows = rows; }
  eq(other) { return other.text === this.text; }
  toDOM(view) {
    const box = document.createElement("div"), table = document.createElement("table");
    box.className = "tablo";
    this.rows.forEach((row, i) => {
      const line = table.insertRow();
      for (const [from, to] of row) {
        const cell = document.createElement(i ? "td" : "th"), old = this.text.slice(from, to);
        cell.textContent = old.replace(/\\\|/g, "|");
        cell.contentEditable = "plaintext-only";
        cell.onkeydown = (e) => {
          const command = e.ctrlKey || e.metaKey, key = e.key.toLowerCase();
          // Saving writes the cell first and then reaches the document. Every other key stays
          // here, otherwise select all would take the whole document and typing would erase it.
          if (command && key === "s") return cell.blur();
          e.stopPropagation();
          if (command && key === "a") { e.preventDefault(); getSelection().selectAllChildren(cell); }
          if (e.key === "Enter") { e.preventDefault(); cell.blur(); }
          if (e.key === "Escape") { cell.textContent = old.replace(/\\\|/g, "|"); cell.blur(); }
        };
        cell.onblur = () => {
          const text = cell.textContent.replace(/\n/g, " ").trim().replace(/\|/g, "\\|");
          if (text === old) return;
          const start = view.posAtDOM(box);
          view.dispatch({ changes: { from: start + from, to: start + to, insert: text } });
        };
        line.append(cell);
      }
    });
    box.append(table);
    return box;
  }
  ignoreEvent() { return true; }
}

const busy = (state, from, to) => state.selection.ranges.some((r) => r.from <= to && r.to >= from);

// Tables change the height of the page, CodeMirror accepts such blocks only from a state field.
function tables(state) {
  const out = [];
  (ensureSyntaxTree(state, Math.min(state.doc.length, 60000), 20) ?? syntaxTree(state)).iterate({
    enter(node) {
      if (node.name !== "Table") return node.name === "Document" || node.name === "Section";
      const text = state.sliceDoc(node.from, node.to), rows = [];
      for (let row = node.node.firstChild; row; row = row.nextSibling) {
        if (row.name !== "TableHeader" && row.name !== "TableRow") continue;
        rows.push(row.getChildren("TableCell").map((c) => [c.from - node.from, c.to - node.from]));
      }
      out.push(Decoration.replace({ widget: new Table(text, rows), block: true }).range(node.from, node.to));
      return false;
    },
  });
  return Decoration.set(out);
}

const blocks = StateField.define({
  create: tables,
  update: (old, tr) => (tr.docChanged || syntaxTree(tr.state) !== syntaxTree(tr.startState) ? tables(tr.state) : old),
  provide: (f) => [EditorView.decorations.from(f), EditorView.atomicRanges.of((v) => v.state.field(f))],
});

// Only the visible part is decorated, so the cost does not grow with the document.
function inline(view) {
  const { state } = view, list = [];
  for (const { from, to } of view.visibleRanges) {
    syntaxTree(state).iterate({
      from, to,
      enter(node) {
        const { name } = node;
        if (name === "FencedCode") list.push([node.from, node.to, style("c")]);
        if (name === "Table" || name === "FencedCode") return false;
        const line = state.doc.lineAt(node.from), active = busy(state, line.from, line.to);
        const level = /^ATXHeading(\d)$/.exec(name);
        if (level) list.push([line.from, line.from, Decoration.line({ class: `h${level[1]}` })]);
        else if (name === "Blockquote") {
          for (let at = node.from; at <= node.to; at = state.doc.lineAt(at).to + 1) list.push([state.doc.lineAt(at).from, state.doc.lineAt(at).from, Decoration.line({ class: "q" })]);
        } else if (INLINE[name]) list.push([node.from, node.to, style(INLINE[name])]);
        else if (name === "TaskMarker" && !active) list.push([node.from, node.to, Decoration.replace({ widget: new Task(/x/i.test(state.sliceDoc(node.from, node.to)), node.from) })]);
        else if (name === "ListMark" && !active && /[-*+]/.test(state.sliceDoc(node.from, node.to))) {
          const task = node.node.nextSibling?.name === "Task";
          list.push([node.from, node.to + (task ? 1 : 0), task ? hide : Decoration.replace({ widget: new Dot() })]);
        } else if (MARKS.has(name)) {
          if (name === "URL" && node.node.parent.name !== "Link") return;
          const space = (name === "HeaderMark" || name === "QuoteMark") && state.sliceDoc(node.to, node.to + 1) === " " ? 1 : 0;
          list.push([node.from, node.to + space, active ? style("m") : hide]);
        }
      },
    });
  }
  list.sort((a, b) => a[0] - b[0] || a[2].startSide - b[2].startSide || a[1] - b[1]);
  const set = new RangeSetBuilder();
  for (const [from, to, deco] of list) if (from < to || deco.spec.class) set.add(from, to, deco);
  return set.finish();
}

const marks = ViewPlugin.fromClass(class {
  constructor(view) { this.decorations = inline(view); }
  update(u) {
    if (u.docChanged || u.viewportChanged || u.selectionSet || syntaxTree(u.state) !== syntaxTree(u.startState)) this.decorations = inline(u.view);
  }
}, { decorations: (v) => v.decorations });

export const preview = [blocks, marks];
