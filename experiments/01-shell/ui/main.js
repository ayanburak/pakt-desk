/**
 * file: experiments/01-shell/ui/main.js
 * importable: no
 *
 * description: Connects the document, conversation and terminal, and measures them when asked.
 */

// XXX: The page has no React, the numbers show the floor of the shell and not of the product.

import { EditorState, Compartment } from "@codemirror/state";
import { EditorView, keymap, drawSelection } from "@codemirror/view";
import { defaultKeymap, history, historyKeymap } from "@codemirror/commands";
import { markdown, markdownLanguage } from "@codemirror/lang-markdown";
import { Terminal } from "@xterm/xterm";
import { FitAddon } from "@xterm/addon-fit";
import { messages } from "./messages.js";
import { preview } from "./preview.js";
import "./main.css";

const { invoke, Channel } = window.__TAURI__.core;
const $ = (id) => document.getElementById(id);
const pause = (ms) => new Promise((r) => setTimeout(r, ms));

// A covered window receives no frames, the timer keeps the measurement from waiting forever.
let missed = 0;
const frame = () => new Promise((resolve) => {
  const timer = setTimeout(() => { missed++; resolve(performance.now()); }, 500);
  requestAnimationFrame((now) => { clearTimeout(timer); resolve(now); });
});

// --- Document ---

const mode = new Compartment();
let formatted = true;
const editor = new EditorView({ parent: $("belge") });

function load(text) {
  editor.setState(EditorState.create({
    doc: text,
    extensions: [history(), drawSelection(), EditorView.lineWrapping, markdown({ base: markdownLanguage }), mode.of(formatted ? preview : []),
      EditorView.updateListener.of((u) => { if (u.docChanged) $("durum").textContent = "Kaydedilmedi, Ctrl S kaydeder"; }),
      keymap.of([...defaultKeymap, ...historyKeymap])],
  }));
}

// CodeMirror keeps lines without their ending, a Windows style file needs it back.
let ending = "\n";
async function save() {
  try {
    await invoke("doc_save", { text: editor.state.doc.toString().replaceAll("\n", ending) });
    $("durum").textContent = "Kaydedildi";
  } catch (err) {
    $("durum").textContent = `Kaydedilemedi: ${err}`;
  }
}

// The whole window listens, saving also has to work from a table cell or the message box.
addEventListener("keydown", (e) => {
  if (!(e.ctrlKey || e.metaKey) || e.key.toLowerCase() !== "s") return;
  e.preventDefault();
  save();
});

$("kaynak").onclick = () => {
  formatted = !formatted;
  editor.dispatch({ effects: mode.reconfigure(formatted ? preview : []) });
  $("kaynak").textContent = formatted ? "Kaynağı göster" : "Biçimli göster";
};
$("tema").onclick = () => {
  const root = document.documentElement;
  root.dataset.theme = root.dataset.theme === "dark" ? "light" : "dark";
  term.options.theme = colors();
};

// --- Conversation ---

const TEXTS = [
  "Bütçe bölümünü kontrol et. Eksik bir durum var mı?",
  "Bir durum eksik. Bütçe dolduğunda ne olacağı yazmıyor. Üç davranış mümkün: görevi durdurmak, uyarıp devam etmek ya da sana sormak.",
  "Bana sorsun. Belgeye ekleyip farkı göster.",
  "Öneriyi hazırladım. Belgede bir satır değişecek. Onaylamadan dosyaya yazmıyorum. ".repeat(4),
];

const chat = messages($("akis"));

$("form").onsubmit = (e) => {
  e.preventDefault();
  if (!$("mesaj").value.trim()) return;
  chat.add([$("mesaj").value, "Bu bir deneme, ajan bağlı değil."]);
  $("mesaj").value = "";
  $("akis").scrollTop = $("akis").scrollHeight;
};

// --- Terminal ---

const colors = () => {
  const css = getComputedStyle(document.documentElement);
  return { background: css.getPropertyValue("--bg"), foreground: css.getPropertyValue("--ink"), cursor: css.getPropertyValue("--ink"), selectionBackground: css.getPropertyValue("--pick") };
};
const term = new Terminal({ fontFamily: '"IBM Plex Mono","Noto Mono",monospace', fontSize: 14, theme: colors(), scrollback: 5000 });
const fit = new FitAddon();
let watch = null;

async function terminal() {
  term.loadAddon(fit);
  term.open($("terminal"));
  fit.fit();
  const out = new Channel();
  out.onmessage = (data) => {
    const bytes = new Uint8Array(data);
    watch?.(bytes);
    term.write(bytes, () => invoke("term_drawn", { bytes: bytes.length }));
  };
  await invoke("term_open", { cols: term.cols, rows: term.rows, out });
  term.onData((text) => invoke("term_write", { text }));
  term.onResize(({ cols, rows }) => invoke("term_resize", { cols, rows }));
  new ResizeObserver(() => fit.fit()).observe($("terminal"));
}

// --- Measurements ---

const at = (list, part) => list.toSorted((a, b) => a - b)[Math.floor((list.length - 1) * part)].toFixed(1);
const tell = (text) => invoke("report", { text });

// Every number has to arrive once and in order, a gap means lost output.
async function flood(count) {
  const text = new TextDecoder();
  let rest = "", want = 1, wrong = 0, bytes = 0;
  const done = new Promise((resolve) => {
    watch = (chunk) => {
      bytes += chunk.length;
      const lines = (rest + text.decode(chunk, { stream: true })).split("\r\n");
      rest = lines.pop();
      for (const line of lines) {
        // The shell puts a control code before the first number.
        const number = Number(/(?:^|\r)(\d+)$/.exec(line)?.[1] ?? NaN);
        if (number) { if (number !== want) wrong++; want = number + 1; }
      }
      if (want > count) resolve();
    };
  });
  const began = performance.now();
  await invoke("term_write", { text: `seq 1 ${count}\n` });
  await Promise.race([done, pause(15000)]);
  await new Promise((r) => term.write("", r));
  watch = null;
  return `terminal lines=${want - 1}/${count} wrong=${wrong} bytes=${bytes} ms=${(performance.now() - began).toFixed(0)}`;
}

async function measure() {
  await tell("READY");
  await pause(3000);
  await tell("IDLE");
  await pause(1200);

  const box = $("akis"), all = [];
  for (let i = 0; i < 2499; i++) all.push(...TEXTS);
  const began = performance.now();
  chat.add(all);
  box.scrollHeight;
  await frame();
  await tell(`chat messages=${chat.count()} fill_ms=${(performance.now() - began).toFixed(0)} drawn=${box.querySelectorAll("section > div").length} focus=${document.hasFocus()}`);

  // Down from the top, then a jump to the unseen end and up, where wrong height guesses would show.
  for (const [step, check] of [[700, false], [-700, false], [700, true], [-700, true]]) {
    box.scrollTop = step < 0 ? box.scrollHeight : 0;
    await pause(300);
    const frames = [];
    let last = await frame(), moved = 0, blank = 0;
    missed = 0;
    for (let i = 0; i < 150 && missed < 5; i++) {
      if (!check) {
        box.scrollTop += step;
        const now = await frame();
        frames.push(now - last);
        last = now;
        continue;
      }
      const area = box.getBoundingClientRect(), point = [area.left + 60, area.top + (step > 0 ? area.height - 20 : 20)];
      const mark = document.elementsFromPoint(...point).find((e) => e.parentElement?.group);
      const old = mark?.getBoundingClientRect().top;
      box.scrollTop += step;
      await frame();
      await new Promise((r) => setTimeout(r));
      if (mark?.isConnected && Math.abs(mark.getBoundingClientRect().top - old + step) > 2) moved++;
      if (![0.2, 0.5, 0.8].some((y) => document.elementsFromPoint(area.left + area.width / 2, area.top + area.height * y).some((e) => e.parentElement?.group))) blank++;
    }
    await tell(check ? `scroll step=${step} jumped=${moved} blank=${blank}` : `scroll step=${step} missed=${missed} frame_median=${at(frames, 0.5)} frame_p95=${at(frames, 0.95)} worst=${at(frames, 1)}`);
  }
  await tell(await flood(200000));

  const small = editor.state.doc.toString();
  for (const kb of [20, 256]) {
    load(small.repeat(Math.ceil((kb * 1024) / small.length)).slice(0, kb * 1024));
    await pause(800);
    const times = [];
    for (let i = 0; i < 60; i++) {
      const pos = Math.floor(editor.state.doc.length / 2);
      if (i === 0) editor.dispatch({ selection: { anchor: pos }, scrollIntoView: true });
      await pause(20);
      const start = performance.now();
      editor.dispatch(editor.state.replaceSelection("a"));
      editor.contentDOM.offsetHeight;
      times.push(performance.now() - start);
    }
    await tell(`typing document=${kb}KB work_median=${at(times, 0.5)}ms work_p95=${at(times, 0.95)}ms worst=${at(times, 1)}ms`);
  }
  await tell("FULL");
  await pause(1500);
  await invoke("quit");
}

const began = Date.now();
const source = await invoke("doc_read").catch((err) => `# Belge açılamadı\n\n${err}`);
ending = source.includes("\r\n") ? "\r\n" : "\n";
load(source);
chat.add(TEXTS);
await terminal();
await frame();
await frame();
if (await invoke("auto")) {
  await tell(`TIMES page=${performance.timeOrigin.toFixed(0)} script=${began} drawn=${Date.now()}`);
  await measure();
}
