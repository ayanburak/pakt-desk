/**
 * file: tools/measure_page.js
 * importable: no
 *
 * description: Drives the page during a measurement, opens a document and types into it.
 */

// NOTE: tools/measure.py adds this script to a separate copy of the page, it is no part of the
// product. The clicks go through the visible buttons, so the measured path is the one of a user.
// Typing is simulated inside the page and leaves out the delay of keyboard and display.

const REST = 8000;
const PAUSE = 100;

const wait = (time) => new Promise((resolve) => setTimeout(resolve, time));
const note = (name, value) => localStorage.setItem(`measure:${name}`, JSON.stringify(value));

async function find(selector) {
  for (;;) {
    const found = document.querySelector(selector);
    if (found) return found;
    await wait(50);
  }
}

async function type(area) {
  const line = [...document.querySelectorAll(".cm-line")].find((l) => l.textContent.length > 40);
  area.focus();
  getSelection().collapse(line, 0);
  await wait(300);
  const times = [];
  for (const letter of "the quick brown fox jumps over it ".repeat(2)) {
    const began = performance.now();
    document.execCommand("insertText", false, letter);
    await new Promise((resolve) => requestAnimationFrame(() => setTimeout(resolve, 0)));
    times.push(Math.round(performance.now() - began));
    await wait(PAUSE);
  }
  times.sort((a, b) => a - b);
  return { median: times[times.length >> 1], worst: times.at(-1), typed: area.textContent.includes("quick brown") };
}

// The times between two frames while the text moves by a third of the window each time.
async function scroll() {
  const box = document.querySelector(".cm-scroller");
  const times = [];
  let last = performance.now();
  for (let n = 0; n < 120; n++) {
    box.scrollTop += innerHeight / 3;
    await new Promise((resolve) => requestAnimationFrame(resolve));
    times.push(Math.round(performance.now() - last));
    last = performance.now();
  }
  box.scrollTop = 0;
  await wait(500);
  times.sort((a, b) => a - b);
  return { median: times[60], late: times[114], worst: times.at(-1) };
}

(async () => {
  (await find("main.card button.primary")).click();
  const file = await find('button[title="doc.md"]');
  note("project", true);
  await wait(REST);
  const began = performance.now();
  file.click();
  const area = await find(".cm-content");
  note("document", Math.round(performance.now() - began));
  await wait(REST);
  note("scroll", await scroll());
  note("result", await type(area));
})();
