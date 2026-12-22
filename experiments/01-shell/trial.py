"""
file: experiments/01-shell/trial.py
importable: no

Build the application first, then run this file. OPEN_ONLY=1 stops after the window opens.
The word try opens the window for a person, with a temporary copy of the sample. A window opens by itself and closes when the
measurements end.

description: Starts the Tauri trial, reads its memory, processor use and opening time.
"""

# NOTE: Memory is the proportional share of every process the window started, so libraries used
# by other programs are not counted twice.

import os, pathlib, shutil, subprocess, sys, tempfile, threading, time

HERE = pathlib.Path(__file__).parent
APP = HERE / f"src-tauri/target/{os.environ.get('PROFILE', 'release')}/shell-trial"
SAMPLE = HERE / "sample.md"


# Lists the process and everything below it.
def family(root):
    parents = {}
    for entry in pathlib.Path("/proc").glob("[0-9]*/stat"):
        try:
            parents[int(entry.parent.name)] = int(entry.read_text().rsplit(")", 1)[1].split()[1])
        except OSError:
            pass
    found = [root]
    for pid in found:
        found += [child for child, parent in parents.items() if parent == pid]
    return found


# Reads memory in MB and used processor time in seconds, one entry for each process.
def usage(root):
    rows, cpu = {}, 0
    for pid in family(root):
        try:
            name = pathlib.Path(f"/proc/{pid}/comm").read_text().strip()
            pss = next(l for l in open(f"/proc/{pid}/smaps_rollup") if l.startswith("Pss:"))
            stat = pathlib.Path(f"/proc/{pid}/stat").read_text().rsplit(")", 1)[1].split()
        except (OSError, StopIteration):
            continue
        rows[name] = rows.get(name, 0) + int(pss.split()[1]) / 1024
        cpu += (int(stat[11]) + int(stat[12])) / os.sysconf("SC_CLK_TCK")
    return rows, cpu


# Opens the window for a person and leaves nothing behind after it closes.
def try_out(home):
    document = pathlib.Path(home, "sample.md")
    shutil.copy(SAMPLE, document)
    env = os.environ | {"XDG_DATA_HOME": home, "XDG_CACHE_HOME": home, "XDG_CONFIG_HOME": home}
    subprocess.run([APP, document], env=env)


# Runs the application once and prints a line for each stage.
def run(number, home):
    document = pathlib.Path(home, "sample.md")
    shutil.copy(SAMPLE, document)
    env = os.environ | {"TRIAL_AUTO": "1", "XDG_DATA_HOME": home, "XDG_CACHE_HOME": home, "XDG_CONFIG_HOME": home}
    began, clock = time.monotonic(), time.time() * 1000
    app = subprocess.Popen([APP, document], stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True, env=env)
    cpu = 0
    limit = threading.Timer(35, app.kill)
    limit.start()
    try:
        for line in app.stdout:
            line = line.strip()
            if line in ("READY", "IDLE", "FULL"):
                passed = time.monotonic() - began
                if line == "IDLE":
                    time.sleep(0.2)
                rows, used = usage(app.pid)
                detail = " ".join(f"{k}={v:.0f}" for k, v in rows.items())
                extra = f" opening_ms={passed * 1000:.0f}" if line == "READY" else f" cpu_since_last={used - cpu:.2f}s"
                print(f"run {number} {line} memory={sum(rows.values()):.0f}MB {detail}{extra}", flush=True)
                cpu = used
                if line == "READY" and "OPEN_ONLY" in os.environ:
                    app.kill()
                    break
            elif line.startswith("TIMES"):
                times = (part.split("=") for part in line.split()[1:])
                print(f"run {number} opening " + " ".join(f"{k}_ms={float(v) - clock:.0f}" for k, v in times), flush=True)
            else:
                print(f"run {number} {line}", flush=True)
        app.wait(5)
    finally:
        limit.cancel()
        app.kill()


# The first run fills the font and graphics caches, later runs show an ordinary opening.
with tempfile.TemporaryDirectory(prefix="shell-trial-", ignore_cleanup_errors=True) as home:
    if sys.argv[1:] == ["try"]:
        sys.exit(try_out(home))
    for number in range(int(sys.argv[1]) if len(sys.argv) > 1 else 2):
        run(number + 1, home)
