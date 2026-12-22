#!/usr/bin/env python3
"""
file: tools/measure.py
importable: no

Build the package first with npm run package, then run python3 tools/measure.py. A window opens
and closes several times. The results belong in docs/technical/teknik.md.

description: Measures opening time, memory, idle processor use and package size of the release build.
"""

# NOTE: Every run gets a temporary home and the stand-in for Codex, so no setting, project or
# account of the user is touched. Memory is the proportional share of the window, its web
# processes and the core. Opening ends when the page asks the core for its folder, which is right
# before the trust question appears.

import json
import os
import signal
import statistics
import subprocess
import tempfile
import time
from datetime import datetime
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
RELEASE = ROOT / "target" / "release"
RUNS = 5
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


def run(number):
    with tempfile.TemporaryDirectory(prefix="measure-", ignore_cleanup_errors=True) as home:
        for name in ("run", "project"):
            os.mkdir(os.path.join(home, name))
        # The display socket lives in the normal runtime folder, its full path keeps it reachable.
        display = os.path.join(os.environ.get("XDG_RUNTIME_DIR", ""), os.environ.get("WAYLAND_DISPLAY", "wayland-0"))
        mark = f"WORKSPACE_MEASURE={os.getpid()}-{number}"
        env = {**os.environ, "HOME": home, "XDG_DATA_HOME": home + "/data", "XDG_STATE_HOME": home + "/state", "XDG_CACHE_HOME": home + "/cache",
               "XDG_CONFIG_HOME": home + "/config", "XDG_RUNTIME_DIR": home + "/run", "WAYLAND_DISPLAY": display, "WORKSPACE_LOG": "debug",
               "WORKSPACE_CODEX": str(ROOT / "tests" / "codex_stand_in.py"), "WORKSPACE_MEASURE": mark.split("=")[1]}
        began = time.time()
        window = subprocess.Popen([RELEASE / "workspace-desktop", home + "/project"], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        try:
            log = Path(home) / "state" / "workspace-dev" / "core.log"
            while not (shown := opened(log)) and time.time() < began + 15:
                time.sleep(0.05)
            time.sleep(3)
            folders = list(family(mark.encode()))
            result = {"opening": shown and round(shown - began, 2), "memory": round(memory(folders)), "processes": len(folders)}
            if number == 0:
                time.sleep(SETTLE)
                before = ticks(folders)
                time.sleep(IDLE)
                result["idle_cpu_percent"] = round((ticks(folders) - before) / os.sysconf("SC_CLK_TCK") / IDLE * 100, 2)
            return result
        finally:
            window.terminate()
            window.wait()
            for folder in family(mark.encode()):
                os.kill(int(folder.name), signal.SIGTERM)
            time.sleep(0.5)


if __name__ == "__main__":
    results = []
    for number in range(RUNS):
        results.append(run(number))
        print(json.dumps(results[-1]), flush=True)
    times = [r["opening"] for r in results if r["opening"]]
    print("opening median", statistics.median(times), "worst", max(times), "memory", max(r["memory"] for r in results))
    for package in (RELEASE / "bundle" / "deb").glob("*.deb"):
        print(package.name, round(package.stat().st_size / 1e6, 1), "MB")
