#!/usr/bin/env python3
"""
file: tools/check.py
importable: no

Run it from any folder with python3 tools/check.py. Naming groups after it runs only those, for
example python3 tools/check.py rust ui. The groups run beside each other.

description: Runs every automatic check of the repository, the same ones the build server runs.
"""

# NOTE: Dependency audits need cargo-deny and the network. The build server installs it, here the
# group is skipped with a visible note when the program is missing.

import json
import os
import re
import shutil
import subprocess
import sys
import time
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent

# Which crates a crate may use. The compiler enforces the rest.
LAYERS = {
    "domain": set(),
    "application": {"domain"},
    "infrastructure": {"application", "domain"},
    "client": set(),
    "command": {"client"},
    "core-service": {"application", "client", "command", "domain", "infrastructure"},
    "desktop": {"client"},
}
# The inner layers stay free of storage, windows and network libraries.
OUTSIDE = {"domain": {"serde"}, "application": {"async-trait", "tokio", "tracing", "uuid"}}


# --- Rules of this repository ---

def layers():
    """Reports crates that depend on a layer they must not know."""
    raw = subprocess.run(["cargo", "metadata", "--no-deps", "--format-version", "1", "--locked"], cwd=ROOT, capture_output=True, text=True, check=True).stdout
    for crate in json.loads(raw)["packages"]:
        name = crate["name"]
        used = {d["name"] for d in crate["dependencies"] if d["kind"] is None}
        if name not in LAYERS:
            yield f"{name} has no entry in tools/check.py"
            continue
        yield from (f"{name} must not depend on {d}" for d in sorted((used & LAYERS.keys()) - LAYERS[name]))
        if name in OUTSIDE:
            yield from (f"{name} must not use the library {d}" for d in sorted(used - LAYERS.keys() - OUTSIDE[name]))


def imports():
    """Reports interface files that reach into another feature or upwards."""
    ui = ROOT / "ui"
    for file in ui.rglob("*.ts*"):
        area = file.relative_to(ui).parts
        for target in re.findall(r'(?:from|import)\s*\(?"(\.[^"]+)"', file.read_text()):
            goal = Path(os.path.normpath(file.parent / target)).relative_to(ui).parts
            wrong = area[0] == "shared" and goal[0] not in ("shared", "translations")
            wrong |= area[0] == "features" and goal[0] == "features" and goal[1] != area[1]
            wrong |= area[0] == "features" and goal[0] == "app"
            if wrong:
                yield f"{file.relative_to(ROOT)} must not import {target}"
        if "@tauri-apps" in file.read_text() and area != ("shared", "core.ts"):
            yield f"{file.relative_to(ROOT)} must reach the window through ui/shared/core.ts"


def links():
    """Reports links in Markdown files that lead nowhere."""
    listed = subprocess.run(["git", "ls-files", "-co", "--exclude-standard", "*.md"], cwd=ROOT, capture_output=True, text=True, check=True).stdout
    for name in listed.splitlines():
        file = ROOT / name
        if "sample" in file.name or not file.exists():
            continue
        text = re.sub(r"```.*?```", "", file.read_text(), flags=re.S)
        for target in re.findall(r"\]\(([^)\s]+)\)", text):
            path = target.split("#")[0]
            if path and "://" not in path and not (file.parent / path).exists():
                yield f"{name} links to the missing {target}"


# --- Running ---

GROUPS = {
    "rules": [layers, imports, links],
    "rust": [
        ["cargo", "fmt", "--check"],
        ["cargo", "clippy", "--workspace", "--all-targets", "--locked", "--", "-D", "warnings"],
        ["cargo", "test", "--workspace", "--locked", "--quiet"],
    ],
    "ui": [["npx", "biome", "ci", "."], ["npx", "tsc", "--noEmit"], ["npx", "vitest", "run"]],
    "dependencies": [["cargo", "deny", "--locked", "check"], ["npm", "audit", "--audit-level=high"]],
}


# A group stops at its first failure, later steps would only repeat the same cause.
def run(group):
    for step in GROUPS[group]:
        began = time.time()
        if callable(step):
            name, output = step.__name__, "\n".join(step())
            good = not output
        else:
            name = " ".join(step[:3])
            if step[:2] == ["cargo", "deny"] and not shutil.which("cargo-deny"):
                print(f"skip  {group:13}{name}, cargo-deny is not installed", flush=True)
                continue
            done = subprocess.run(step, cwd=ROOT, capture_output=True, text=True)
            good, output = done.returncode == 0, done.stdout + done.stderr
        print(f"{'ok' if good else 'FAIL':6}{group:13}{name} {time.time() - began:.1f}s", flush=True)
        if not good:
            print(output, flush=True)
            return False
    return True


if __name__ == "__main__":
    wanted = sys.argv[1:] or list(GROUPS)
    # The desktop crate embeds the built page, a placeholder is enough for the checks.
    page = ROOT / "dist" / "index.html"
    if not page.exists():
        page.parent.mkdir(exist_ok=True)
        page.write_text("<!doctype html><title>Placeholder</title>")
    with ThreadPoolExecutor() as pool:
        sys.exit(0 if all(list(pool.map(run, wanted))) else 1)
