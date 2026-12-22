#!/usr/bin/env python3
"""
file: tools/measure.py
importable: no

Build the package first with npm run package, then run python3 tools/measure.py. A window opens
and closes several times. The results belong in docs/technical/teknik.md.

python3 tools/measure.py document measures an open document instead. It builds its own copy of the
window below target/measure, because only a script inside the page can answer the trust question.

description: Measures opening time, memory, idle processor use and package size of the release build.
"""

# NOTE: Every run gets a temporary home and the stand-in for Codex, so no setting, project or
# account of the user is touched. Memory is the proportional share of the window, its web
# processes and the core. Opening ends when the page asks the core for its folder, which is right
# before the trust question appears.

import json
import os
import shutil
import signal
import sqlite3
import statistics
import subprocess
import sys
import tempfile
import time
from contextlib import closing, contextmanager
from datetime import datetime
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
RELEASE = ROOT / "target" / "release"
MEASURE = ROOT / "target" / "measure"
RUNS = 5
LIMIT = 60
IDLE = 60
# The web engine is busy for some seconds after opening.
SETTLE = 12


# The web engine starts its processes inside a sandbox, so the family is found through a
# variable that all of them inherit instead of their parents.
def family(mark):
    for folder in Path("/proc").iterdir():
        if folder.name.isdigit():
            try:
                if mark in (folder / "environ").read_bytes().split(b"\0"):
                    yield folder
            except OSError:
                pass


def memory(folders):
    total = 0
    for folder in folders:
        try:
            total += next(int(l.split()[1]) for l in (folder / "smaps_rollup").read_text().splitlines() if l.startswith("Pss:"))
        except (OSError, StopIteration):
            pass
    return total / 1024


def ticks(folders):
    total = 0
    for folder in folders:
        try:
            fields = (folder / "stat").read_text().rsplit(")", 1)[1].split()
            total += int(fields[11]) + int(fields[12])
        except OSError:
            pass
    return total


def opened(log):
    for line in log.read_text().splitlines() if log.exists() else []:
        if 'kind="open_project"' in line:
            return datetime.fromisoformat(line.split()[0]).timestamp()
    return None


# Starts the window with a temporary home and ends it together with everything it started.
@contextmanager
def window(folder):
    with tempfile.TemporaryDirectory(prefix="measure-", ignore_cleanup_errors=True) as home:
        for name in ("run", "project"):
            os.mkdir(os.path.join(home, name))
        # The display socket lives in the normal runtime folder, its full path keeps it reachable.
        display = os.path.join(os.environ.get("XDG_RUNTIME_DIR", ""), os.environ.get("WAYLAND_DISPLAY", "wayland-0"))
        mark = f"{os.getpid()}-{time.time()}"
        env = {**os.environ, "HOME": home, "XDG_DATA_HOME": home + "/data", "XDG_STATE_HOME": home + "/state", "XDG_CACHE_HOME": home + "/cache",
               "XDG_CONFIG_HOME": home + "/config", "XDG_RUNTIME_DIR": home + "/run", "WAYLAND_DISPLAY": display, "WORKSPACE_LOG": "debug",
               "WORKSPACE_CODEX": str(ROOT / "tests" / "codex_stand_in.py"), "WORKSPACE_MEASURE": mark}

        def start():
            return subprocess.Popen([folder / "workspace-desktop", home + "/project"], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)

        def folders():
            return list(family(f"WORKSPACE_MEASURE={mark}".encode()))

        process = []
        try:
            yield Path(home), lambda: process.append(start()), folders
        finally:
            for started in process:
                started.terminate()
                started.wait()
            for left in folders():
                os.kill(int(left.name), signal.SIGTERM)
            time.sleep(0.5)


# --- Opening ---

def opening(number):
    with window(RELEASE) as (home, start, folders):
        began = time.time()
        start()
        log = home / "state" / "workspace-dev" / "core.log"
        while not (shown := opened(log)) and time.time() < began + 15:
            time.sleep(0.05)
        time.sleep(3)
        seen = folders()
        result = {"opening": shown and round(shown - began, 2), "memory": round(memory(seen)), "processes": len(seen)}
        if number == 0:
            time.sleep(SETTLE)
            before = ticks(seen)
            time.sleep(IDLE)
            result["idle_cpu_percent"] = round((ticks(seen) - before) / os.sysconf("SC_CLK_TCK") / IDLE * 100, 2)
        return result


# --- Open document ---

# The page is the built one with one more script. The program itself is the same.
def build():
    page = MEASURE / "page"
    shutil.rmtree(page, ignore_errors=True)
    shutil.copytree(ROOT / "dist", page)
    shutil.copy(ROOT / "tools" / "measure_page.js", page / "measure.js")
    index = page / "index.html"
    index.write_text(index.read_text().replace("</body>", '<script src="/measure.js" defer></script></body>'))
    config = {"build": {"frontendDist": str(page), "beforeBuildCommand": ""}}
    subprocess.run(["npx", "tauri", "build", "--no-bundle", "--config", json.dumps(config)], cwd=ROOT, check=True,
                   env={**os.environ, "CARGO_TARGET_DIR": str(MEASURE)}, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    shutil.copy2(RELEASE / "workspace-core", MEASURE / "release" / "workspace-core")


# The page leaves its results in the storage of the web engine, which is a small database.
def notes(home):
    found = {}
    for path in home.rglob("*.localstorage"):
        try:
            with closing(sqlite3.connect(f"file:{path}?mode=ro", uri=True, timeout=1)) as db:
                rows = db.execute("SELECT key, value FROM ItemTable WHERE key LIKE 'measure:%'")
                found.update({key[8:]: json.loads(bytes(value).decode("utf-16-le")) for key, value in rows})
        except sqlite3.Error:
            pass
    return found


def names(folders):
    parts = {}
    for folder in folders:
        try:
            name = (folder / "comm").read_text().strip()
        except OSError:
            continue
        parts[name] = parts.get(name, 0) + round(memory([folder]))
    return parts


def document(name, text):
    result = {"name": name, "bytes": len(text)}
    with window(MEASURE / "release") as (home, start, folders):
        (home / "project" / "doc.md").write_text(text)
        start()
        end, done = time.time() + LIMIT, {}
        while "result" not in done and time.time() < end:
            time.sleep(1)
            done, seen = notes(home), folders()
            step = "typed" if "result" in done else "open" if "document" in done else "project" if "project" in done else None
            if step:
                result[step] = {"memory": round(memory(seen)), **names(seen)}
        return {**result, **done}


if __name__ == "__main__":
    if sys.argv[1:] == ["document"]:
        build()
        prose = "## Section\n\nA paragraph with **bold** text, a [link](a.md) and `code` in one line. More plain words follow here.\n\n"
        tables = prose + "| A | B |\n|---|---|\n| one | two |\n\n"
        size = 256 * 1024
        for name, text in (("5 KB", tables * 30), ("256 KB prose", prose * (size // len(prose))), ("256 KB with tables", tables * (size // len(tables)))):
            print(json.dumps(document(name, text)), flush=True)
        sys.exit()
    results = []
    for number in range(RUNS):
        results.append(opening(number))
        print(json.dumps(results[-1]), flush=True)
    times = [r["opening"] for r in results if r["opening"]]
    print("opening median", statistics.median(times), "worst", max(times), "memory", max(r["memory"] for r in results))
    for package in (RELEASE / "bundle" / "deb").glob("*.deb"):
        print(package.name, round(package.stat().st_size / 1e6, 1), "MB")
