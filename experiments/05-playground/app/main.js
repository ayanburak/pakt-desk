/**
 * file: experiments/05-playground/app/main.js
 * importable: no
 *
 * description: Plays the application. It opens each untrusted page and watches its own health.
 */

const { invoke } = window.__TAURI__.core;
const pause = (ms) => new Promise((r) => setTimeout(r, ms));
const report = (text) => invoke("report", { text });

// A gap in the beat means the application could not answer the user.
let last = performance.now(), gap = 0, count = 0;
setInterval(() => {
  const now = performance.now();
  gap = Math.max(gap, now - last);
  last = now;
  document.getElementById("sayac").textContent = ++count;
}, 50);

addEventListener("message", (e) => report(String(e.data).slice(0, 400)));

let mode;
async function open(page) {
  await report(`PAGE ${page}`);
  if (mode !== "frame") return invoke("act", { what: page });
  const frame = document.createElement("iframe");
  frame.setAttribute("sandbox", "allow-scripts");
  frame.src = `playground://localhost/${page}`;
  document.getElementById("yer").replaceChildren(frame);
}

async function run() {
  mode = await invoke("setup");
  localStorage.setItem("private", "yes");
  await invoke("secret", { who: "application" });
  await open("attempts.html");
  await pause(6000);
  for (const page of ["move.html", "refresh.html", "form.html", "click.html"]) {
    await open(page);
    await pause(1500);
  }
  await report("PROBE");
  await open("spin.html");
  await pause(2500);
  if (mode === "frame") document.querySelector("iframe").style.display = "none";
  else await invoke("act", { what: "hide" });
  await report("HIDDEN");
  await pause(3000);
  if (mode !== "frame") await invoke("act", { what: "show" });

  gap = 0;
  await open("loop.html");
  await pause(1500);
  if (mode !== "frame") await invoke("act", { what: "stop" });
  await pause(500);
  await report(`BLOCKED longest=${gap.toFixed(0)}ms`);
  if (mode !== "frame" && mode !== "open") {
    await open("memory.html");
    await pause(5000);
    await open("alive.html");
    await pause(1000);
  }
  await invoke("quit");
}

run();
