/**
 * file: experiments/02-markdown/trial.mjs
 * importable: no
 *
 * Run it as node trial.mjs followed by folders or Markdown files. Files are only read,
 * every edit happens in memory. Setting ONLY to the name of one edit runs just that edit,
 * which lets several processes share the work. SHOW lists the places where a patch went wrong. The built-in difficult sample is always included.
 *
 * description: Measures how much untouched Markdown changes under three ways of saving a visual edit.
 */

// NOTE: Whole means the editor writes the complete document again, as most visual editors do.
// Block writes only the edited top level block again. Patch changes only the characters the
// edit needs and keeps the source as the authority.
//
// XXX: Edits are generated from the syntax tree, so this checks the saving method and not a
// real editor. Mapping cursor positions back to the source is the part that remains.

import { readdirSync, readFileSync, statSync } from "node:fs";
import { join } from "node:path";
import { unified } from "unified";
import parse from "remark-parse";
import stringify from "remark-stringify";
import gfm from "remark-gfm";
import front from "remark-frontmatter";
import math from "remark-math";
import { defaultMarkdownParser, defaultMarkdownSerializer } from "prosemirror-markdown";

const SAMPLE = [
  "---", "title: Örnek", "tags: [a,  b]", "---", "", "Başlık", "======", "", "* yıldız", "* madde", "    * iç madde", "",
  "+ artı", "", "1) bir", "2) iki", "", "__kalın__ ve _eğik_ ve *yıldızlı*  ", "satır sonu\\", "devam", "",
  "| a | b |", "|:--|--:|", "| kısa | çok daha uzun bir hücre |", "|x|y|", "", "> [!NOTE]", "> Uyarı metni", "",
  "- [ ] yapılacak", "- [x] bitti", "", "~~~js", "const a = 1", "~~~", "", "<details>", "<summary>Aç</summary>", "", "gizli", "", "</details>", "",
  "Dipnot[^1] ve $x_1 * y$ ve <https://example.com> ve [bağ][ref].", "", "[^1]: Açıklama", "", "[ref]: https://example.com  'Başlık'", "", "***", "", "## Kapalı ##", "", "    girintili kod", "", "Son satır",
].join("\n");

const md = unified().use(parse).use(gfm).use(front, ["yaml", "toml"]).use(math).use(stringify);
const read = (text) => md.parse(text);

// --- Helpers ---

function* walk(node, up = []) {
  yield [node, up];
  for (const child of node.children ?? []) yield* walk(child, [...up, node]);
}

// Positions and neighbouring text nodes differ for the same content, so both are normalised.
function shape(node) {
  const { position, children, ...rest } = node;
  if (!children) return rest;
  const list = [];
  for (const child of children.map(shape)) {
    const last = list.at(-1);
    if (child.type === "text" && last?.type === "text") last.value += child.value;
    else list.push(child);
  }
  return { ...rest, children: list };
}

const same = (a, b) => JSON.stringify(shape(a)) === JSON.stringify(shape(b));

// Common start and end are cut away, the rest is what the edit really touched.
function touched(a, b) {
  const x = a.split("\n"), y = b.split("\n");
  let i = 0, j = 0;
  while (i < x.length && i < y.length && x[i] === y[i]) i++;
  while (j < x.length - i && j < y.length - i && x.at(-1 - j) === y.at(-1 - j)) j++;
  return Math.max(x.length - i - j, y.length - i - j);
}

function files(paths) {
  const out = [];
  for (const path of paths) {
    if (statSync(path).isDirectory()) {
      const inner = readdirSync(path, { withFileTypes: true }).filter((e) => !["node_modules", ".git", ".venv", "venv"].includes(e.name) && !e.isSymbolicLink());
      out.push(...files(inner.filter((e) => e.isDirectory() || e.name.endsWith(".md")).map((e) => join(path, e.name))));
    } else out.push(path);
  }
  return out;
}

// --- Edits ---

// Each edit changes the tree and names the smallest source patch that should have the same effect.
const EDITS = {
  "type a word": {
    fits: (n, up) => n.type === "text" && /[\p{L}]$/u.test(n.value) && !up.some((u) => ["link", "linkReference"].includes(u.type)),
    tree: (n) => { n.value += " yeni"; },
    patch: (n) => [n.position.end.offset, n.position.end.offset, " yeni"],
  },
  "type special characters": {
    fits: (n, up) => n.type === "text" && /[\p{L}]$/u.test(n.value) && !up.some((u) => ["link", "linkReference"].includes(u.type)),
    tree: (n) => { n.value += " *a* _b_ | <c> `d` [e](f) $g$"; },
    patch: (n) => [n.position.end.offset, n.position.end.offset, " *a* _b_ | <c> `d` [e](f) $g$".replace(/[*_|<`[\]$]/g, "\\$&")],
  },
  "delete a word": {
    fits: (n) => n.type === "text" && /^[\p{L}]+ [\p{L}]+ [\p{L}]+/u.test(n.value),
    tree: (n) => { n.value = n.value.replace(/^([\p{L}]+) [\p{L}]+/u, "$1"); },
    patch: (n, src) => {
      const [first, second] = src.slice(n.position.start.offset).split(" ", 2);
      const at = n.position.start.offset + first.length;
      return [at, at + 1 + second.length, ""];
    },
  },
  // One block becomes two here, so writing a single block back cannot be compared.
  "split a paragraph": {
    patchOnly: true,
    fits: (n, up) => n.type === "paragraph" && up.length === 1 && n.children.length === 1 && /^[\p{L}]+ [\p{L}]/u.test(n.children[0].value ?? ""),
    tree: (n, up) => {
      const [, left, right] = /^([\p{L}]+) ([^]*)$/u.exec(n.children[0].value);
      n.children[0].value = left;
      up[0].children.splice(up[0].children.indexOf(n) + 1, 0, { type: "paragraph", children: [{ type: "text", value: right }] });
    },
    patch: (n, src) => {
      const at = src.indexOf(" ", n.position.start.offset);
      return [at, at + 1, src.includes("\r\n") ? "\r\n\r\n" : "\n\n"];
    },
  },
  "make text bold": {
    fits: (n, up) => n.type === "text" && ["paragraph"].includes(up.at(-1)?.type) && up.at(-1).children.length === 1 && /^[\p{L}][^\n]*[\p{L}]$/u.test(n.value),
    tree: (n, up) => { up.at(-1).children = [{ type: "strong", children: [n] }]; },
    patch: (n, src) => [n.position.start.offset, n.position.end.offset, `**${src.slice(n.position.start.offset, n.position.end.offset)}**`],
  },
  "change heading level": {
    fits: (n, up, src) => n.type === "heading" && n.depth < 6 && src[n.position.start.offset] === "#",
    tree: (n) => { n.depth++; },
    patch: (n) => [n.position.start.offset, n.position.start.offset, "#"],
  },
  "toggle a task": {
    fits: (n) => n.type === "listItem" && typeof n.checked === "boolean",
    tree: (n) => { n.checked = !n.checked; },
    patch: (n, src) => {
      const at = src.indexOf("[", n.position.start.offset) + 1;
      return [at, at + 1, n.checked ? " " : "x"];
    },
  },
  "add a list item": {
    fits: (n, up) => n.type === "list" && !n.spread && up.length === 1 && n.children.at(-1).children.length === 1 && n.children.at(-1).checked === null,
    tree: (n) => { n.children.push({ type: "listItem", spread: false, checked: null, children: [{ type: "paragraph", children: [{ type: "text", value: "yeni" }] }] }); },
    patch: (n, src) => {
      const last = n.children.at(-1).position.start;
      let mark = /^(?:[-*+]|\d+[.)])[ \t]+/.exec(src.slice(last.offset))[0];
      if (n.ordered) mark = mark.replace(/\d+/, (v) => String(Number(v) + 1));
      const eol = src.includes("\r\n") ? "\r\n" : "\n";
      return [n.position.end.offset, n.position.end.offset, eol + " ".repeat(last.column - 1) + mark + "yeni"];
    },
  },
  "add a table row": {
    fits: (n, up) => n.type === "table" && up.length === 1,
    tree: (n) => { n.children.push({ type: "tableRow", children: n.children[0].children.map(() => ({ type: "tableCell", children: [{ type: "text", value: "yeni" }] })) }); },
    patch: (n, src) => {
      const eol = src.includes("\r\n") ? "\r\n" : "\n";
      return [n.position.end.offset, n.position.end.offset, `${eol}|${" yeni |".repeat(n.children[0].children.length)}`];
    },
  },
};

// --- Measurement ---

function whole(docs) {
  const tools = {
    "remark, default style": (s) => md.stringify(read(s)),
    "prosemirror-markdown": (s) => defaultMarkdownSerializer.serialize(defaultMarkdownParser.parse(s)),
  };
  for (const [name, save] of Object.entries(tools)) {
    let changed = 0, lost = 0;
    for (const [, src] of docs) {
      const out = save(src);
      if (out.trimEnd() !== src.trimEnd()) changed++;
      if (!same(read(src), read(out))) lost++;
    }
    console.log(`whole  ${name.padEnd(24)} files_changed_without_edit=${changed}/${docs.length} meaning_changed=${lost}`);
  }
}

function edits(docs, perFile) {
  for (const [name, edit] of Object.entries(EDITS)) {
    if (process.env.ONLY && process.env.ONLY !== name) continue;
    const sum = { runs: 0, patchBad: 0, patchLines: 0, blockBad: 0, blockLines: 0 };
    const bad = [];
    for (const [path, src] of docs) {
      const tree = read(src);
      const spots = [...walk(tree)].map(([n, up], i) => [n, up, i]).filter(([n, up]) => edit.fits(n, up, src));
      const step = Math.max(1, Math.floor(spots.length / perFile));
      for (let k = 0; k < spots.length && k < step * perFile; k += step) {
        const [node, , index] = spots[k];
        const want = structuredClone(tree);
        const [target, up] = [...walk(want)][index];
        const top = up[1] ?? target;
        edit.tree(target, up);
        sum.runs++;

        const [from, to, text] = edit.patch(node, src);
        const patched = src.slice(0, from) + text + src.slice(to);
        sum.patchLines += touched(src, patched);
        if (!same(read(patched), want)) { sum.patchBad++; bad.push(`${path}:${node.position.start.line}`); }

        if (edit.patchOnly) continue;
        const block = md.stringify({ type: "root", children: [top] }).trimEnd();
        const rebuilt = src.slice(0, top.position.start.offset) + block + src.slice(top.position.end.offset);
        sum.blockLines += touched(src, rebuilt);
        if (!same(read(rebuilt), want)) sum.blockBad++;
      }
    }
    const mean = (v) => (v / Math.max(1, sum.runs)).toFixed(1);
    console.log(`edit   ${name.padEnd(24)} runs=${String(sum.runs).padEnd(5)} patch: wrong=${sum.patchBad} lines=${mean(sum.patchLines)}   ${edit.patchOnly ? "block: not compared" : `block: wrong=${sum.blockBad} lines=${mean(sum.blockLines)}`}`);
    if (process.env.SHOW) bad.slice(0, 6).forEach((b) => console.log(`         ${b}`));
  }
}

const docs = [["sample", SAMPLE], ["sample-crlf", SAMPLE.replaceAll("\n", "\r\n")], ...files(process.argv.slice(2)).map((p) => [p, readFileSync(p, "utf8")])];
const big = docs.reduce((a, b) => (b[1].length > a[1].length ? b : a));
let began = performance.now();
read(big[1]);
console.log(`files=${docs.length} lines=${docs.reduce((n, [, s]) => n + s.split("\n").length, 0)} largest=${(big[1].length / 1024).toFixed(0)}KB parse=${(performance.now() - began).toFixed(0)}ms`);
if (!process.env.ONLY) whole(docs);
edits(docs, 4);
