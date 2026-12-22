/**
 * file: ui/features/document/preview.ts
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

import { ensureSyntaxTree, syntaxTree } from "@codemirror/language";
import { type EditorState, RangeSetBuilder, StateEffect, StateField, type Transaction } from "@codemirror/state";
import { Decoration, type DecorationSet, EditorView, ViewPlugin, type ViewUpdate, WidgetType } from "@codemirror/view";

const hide = Decoration.replace({});
const style = (name: string) => Decoration.mark({ class: name });
const INLINE: Record<string, string> = {
  StrongEmphasis: "md-strong",
  Emphasis: "md-em",
  Strikethrough: "md-strike",
  InlineCode: "md-code",
  Link: "md-link",
};
const MARKS = new Set(["HeaderMark", "EmphasisMark", "StrikethroughMark", "CodeMark", "LinkMark", "URL", "QuoteMark"]);

class Dot extends WidgetType {
  eq() {
    return true;
  }
  toDOM() {
    const el = document.createElement("span");
    el.className = "md-dot";
    return el;
  }
}

class Task extends WidgetType {
  constructor(
    readonly on: boolean,
    readonly at: number,
  ) {
    super();
  }
  eq(other: Task) {
    return other.on === this.on && other.at === this.at;
  }
  toDOM(view: EditorView) {
    const el = document.createElement("input");
    el.type = "checkbox";
    el.checked = this.on;
    el.onmousedown = (e) => {
      e.preventDefault();
      view.dispatch({ changes: { from: this.at + 1, to: this.at + 2, insert: this.on ? " " : "x" } });
    };
    return el;
  }
  ignoreEvent() {
    return true;
  }
}

type Cells = [number, number][];

// Cells keep their distance from the table start, positions stay right when text above changes.
class Table extends WidgetType {
  constructor(
    readonly text: string,
    readonly rows: Cells[],
  ) {
    super();
  }
  eq(other: Table) {
    return other.text === this.text;
  }
  toDOM(view: EditorView) {
    const box = document.createElement("div"),
      table = document.createElement("table");
    box.className = "wide";
    this.rows.forEach((row, i) => {
      const line = table.insertRow();
      for (const [from, to] of row) {
        const cell = document.createElement(i ? "td" : "th"),
          old = this.text.slice(from, to);
        cell.textContent = old.replace(/\\\|/g, "|");
        cell.contentEditable = "plaintext-only";
        cell.onkeydown = (e) => {
          const command = e.ctrlKey || e.metaKey,
            key = e.key.toLowerCase();
          // Saving writes the cell first and then reaches the document. Every other key stays
          // here, otherwise select all would take the whole document and typing would erase it.
          if (command && key === "s") return cell.blur();
          e.stopPropagation();
          if (command && key === "a") {
            e.preventDefault();
            getSelection()?.selectAllChildren(cell);
          }
          if (e.key === "Enter") {
            e.preventDefault();
            cell.blur();
          }
          if (e.key === "Escape") {
            cell.textContent = old.replace(/\\\|/g, "|");
            cell.blur();
          }
        };
        cell.onblur = () => {
          const text = (cell.textContent ?? "").replace(/\n/g, " ").trim().replace(/\|/g, "\\|");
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
  ignoreEvent() {
    return true;
  }
}

const busy = (state: EditorState, from: number, to: number) =>
  state.selection.ranges.some((r) => r.from <= to && r.to >= from);

// Tables change the height of the page, CodeMirror accepts such blocks only from a state field.
function tables(state: EditorState) {
  const out: ReturnType<Decoration["range"]>[] = [];
  (ensureSyntaxTree(state, Math.min(state.doc.length, 60000), 20) ?? syntaxTree(state)).iterate({
    enter(node) {
      if (node.name !== "Table") return node.name === "Document" || node.name === "Section";
      const text = state.sliceDoc(node.from, node.to),
        rows: Cells[] = [];
      for (let row = node.node.firstChild; row; row = row.nextSibling) {
        if (row.name !== "TableHeader" && row.name !== "TableRow") continue;
        rows.push(row.getChildren("TableCell").map((c): [number, number] => [c.from - node.from, c.to - node.from]));
      }
      out.push(Decoration.replace({ widget: new Table(text, rows), block: true }).range(node.from, node.to));
      return false;
    },
  });
  return Decoration.set(out);
}

const refresh = StateEffect.define<null>();
const PAUSE = 300;

// Finding every table costs too much for each key in a large document. An edit away from tables
// only moves the known ones, the full search follows in the next pause.
const blocks = StateField.define<DecorationSet>({
  create: tables,
  update(old, tr) {
    if (tr.docChanged) return nearTable(old, tr) ? tables(tr.state) : old.map(tr.changes);
    const parsed = syntaxTree(tr.state) !== syntaxTree(tr.startState);
    return parsed || tr.effects.some((effect) => effect.is(refresh)) ? tables(tr.state) : old;
  },
  provide: (f) => [EditorView.decorations.from(f), EditorView.atomicRanges.of((v) => v.state.field(f))],
});

function nearTable(old: DecorationSet, tr: Transaction): boolean {
  let near = false;
  const { doc } = tr.state;
  tr.changes.iterChanges((fromA, toA, fromB, toB) => {
    old.between(Math.max(0, fromA - 1), toA + 1, () => {
      near = true;
    });
    const last = doc.lineAt(toB);
    const lines = doc.sliceString(
      doc.lineAt(Math.max(0, doc.lineAt(fromB).from - 1)).from,
      Math.min(doc.length, last.to + 1),
    );
    if (lines.includes("|")) near = true;
  });
  return near;
}

const search = ViewPlugin.fromClass(
  class {
    timer: ReturnType<typeof setTimeout> | undefined;
    constructor(readonly view: EditorView) {}
    update(update: ViewUpdate) {
      if (!update.docChanged) return;
      clearTimeout(this.timer);
      this.timer = setTimeout(() => this.view.dispatch({ effects: refresh.of(null) }), PAUSE);
    }
    destroy() {
      clearTimeout(this.timer);
    }
  },
);

// Settings at the top of a document are no Markdown. Read as such, their last line would turn the
// text above it into a heading.
function frontMatter(state: EditorState): number {
  if (state.doc.line(1).text.trimEnd() !== "---") return 0;
  for (let n = 2; n <= Math.min(state.doc.lines, 200); n++) {
    if (state.doc.line(n).text.trimEnd() === "---") return state.doc.line(n).to;
  }
  return 0;
}

// Only the visible part is decorated, so the cost does not grow with the document.
function inline(view: EditorView) {
  const { state } = view,
    list: [number, number, Decoration][] = [];
  const front = frontMatter(state);
  for (let at = 0; at < front; at = state.doc.lineAt(at).to + 1)
    list.push([at, at, Decoration.line({ class: "md-mark" })]);
  for (const { from, to } of view.visibleRanges) {
    syntaxTree(state).iterate({
      from,
      to,
      enter(node) {
        const { name } = node;
        if (node.from < front && name !== "Document") return false;
        if (name === "FencedCode") {
          for (let at = Math.max(node.from, from); at <= Math.min(node.to, to); at = state.doc.lineAt(at).to + 1) {
            const start = state.doc.lineAt(at).from;
            list.push([start, start, Decoration.line({ class: "md-block" })]);
          }
        }
        if (name === "Table" || name === "FencedCode") return false;
        const line = state.doc.lineAt(node.from),
          active = busy(state, line.from, line.to);
        const level = /^ATXHeading(\d)$/.exec(name);
        if (level) list.push([line.from, line.from, Decoration.line({ class: `md-h${level[1]}` })]);
        else if (name === "Blockquote") {
          for (let at = node.from; at <= node.to; at = state.doc.lineAt(at).to + 1)
            list.push([state.doc.lineAt(at).from, state.doc.lineAt(at).from, Decoration.line({ class: "md-quote" })]);
        } else if (INLINE[name]) list.push([node.from, node.to, style(INLINE[name] as string)]);
        else if (name === "TaskMarker" && !active)
          list.push([
            node.from,
            node.to,
            Decoration.replace({ widget: new Task(/x/i.test(state.sliceDoc(node.from, node.to)), node.from) }),
          ]);
        else if (name === "ListMark" && !active && /[-*+]/.test(state.sliceDoc(node.from, node.to))) {
          const task = node.node.nextSibling?.name === "Task";
          list.push([node.from, node.to + (task ? 1 : 0), task ? hide : Decoration.replace({ widget: new Dot() })]);
        } else if (MARKS.has(name)) {
          if (name === "URL" && node.node.parent?.name !== "Link") return;
          const space =
            (name === "HeaderMark" || name === "QuoteMark") && state.sliceDoc(node.to, node.to + 1) === " " ? 1 : 0;
          list.push([node.from, node.to + space, active ? style("md-mark") : hide]);
        }
      },
    });
  }
  list.sort((a, b) => a[0] - b[0] || a[2].startSide - b[2].startSide || a[1] - b[1]);
  const set = new RangeSetBuilder<Decoration>();
  for (const [from, to, deco] of list) if (from < to || deco.spec.class) set.add(from, to, deco);
  return set.finish();
}

const marks = ViewPlugin.fromClass(
  class {
    decorations: DecorationSet;
    constructor(view: EditorView) {
      this.decorations = inline(view);
    }
    update(u: ViewUpdate) {
      if (u.docChanged || u.viewportChanged || u.selectionSet || syntaxTree(u.state) !== syntaxTree(u.startState))
        this.decorations = inline(u.view);
    }
  },
  { decorations: (v) => v.decorations },
);

export const preview = [blocks, search, marks];
