"""
file: experiments/04-continuity/core.py
importable: yes

Run it as python3 core.py serve FOLDER to start the core, or python3 core.py bridge FOLDER
to offer its jobs to an agent over MCP. Other scripts talk to it through call.

description: Smallest possible core process that owns jobs and events while its clients come and go.
"""

# NOTE: A job is started in its own session and writes to files. That is what lets it outlive
# both the client and the core. The exit code goes to a file as well, because a restarted core
# is not the parent of the job and cannot ask the system for it.

import json
import os
import socket
import subprocess
import sys
import threading
import time

TOOLS = [
    {"name": "start_job", "description": "Start a long shell command that survives an agent change. Returns its job ID.",
     "inputSchema": {"type": "object", "properties": {"command": {"type": "string"}}, "required": ["command"]}},
    {"name": "job_status", "description": "Read the state of a job started with start_job.",
     "inputSchema": {"type": "object", "properties": {"id": {"type": "string"}}, "required": ["id"]},
     "annotations": {"readOnlyHint": True}},
    {"name": "wait_job", "description": "Wait until a job ends, for at most 45 seconds, and return its state. Use this instead of sleeping.",
     "inputSchema": {"type": "object", "properties": {"id": {"type": "string"}}, "required": ["id"]},
     "annotations": {"readOnlyHint": True}},
]


# --- Client side ---

def call(folder, op, **args):
    """Sends one request to the core and returns its answer."""
    with socket.socket(socket.AF_UNIX) as link:
        link.connect(os.path.join(folder, "core.sock"))
        link.sendall((json.dumps({"op": op, **args}) + "\n").encode())
        return json.loads(link.makefile().readline())


# --- Core side ---

# A process ID can be reused, so the start time is stored next to it.
def born(pid):
    try:
        with open(f"/proc/{pid}/stat") as f:
            part = f.read().rsplit(")", 1)[1].split()
        return None if part[0] == "Z" else part[19]
    except OSError:
        return None


class Core:
    def __init__(self, folder):
        self.folder = folder
        self.book = os.path.join(folder, "jobs.json")
        self.lock = threading.Lock()
        self.events = []
        self.jobs = {}
        if os.path.exists(self.book):
            with open(self.book) as f:
                self.jobs = json.load(f)

    def start_job(self, command):
        with self.lock:
            key = f"job-{len(self.jobs) + 1}"
            base = os.path.join(self.folder, key)
            with open(base + ".out", "w") as out:
                job = subprocess.Popen(["sh", "-c", f"({command}); echo $? > {base}.exit"], cwd=os.path.join(self.folder, "work"),
                                       stdin=subprocess.DEVNULL, stdout=out, stderr=out, start_new_session=True)
            threading.Thread(target=job.wait, daemon=True).start()
            self.jobs[key] = {"pid": job.pid, "born": born(job.pid), "command": command}
            with open(self.book + ".new", "w") as f:
                json.dump(self.jobs, f)
            os.replace(self.book + ".new", self.book)
        return {"id": key}

    # Lost means the process is gone without an exit code, so nobody may assume it finished.
    def job_status(self, id):
        job = self.jobs.get(id)
        if not job:
            return {"error": "unknown job"}
        done = os.path.join(self.folder, id + ".exit")
        if os.path.exists(done):
            with open(done) as f:
                return {"state": "finished", "exit_code": int(f.read())}
        return {"state": "running" if born(job["pid"]) == job["born"] else "lost"}

    # Without this an agent guesses a sleep time and holds its turn open for too long.
    def wait_job(self, id):
        end = time.time() + 45
        while (state := self.job_status(id)).get("state") == "running" and time.time() < end:
            time.sleep(0.2)
        return state

    # Stands in for an agent turn, events keep arriving while no client is connected.
    def stream(self, count):
        def work():
            for n in range(count):
                self.events.append({"seq": len(self.events) + 1, "text": f"part {n + 1}"})
                time.sleep(0.1)
        threading.Thread(target=work, daemon=True).start()
        return {"ok": True}

    def read(self, after):
        return {"events": self.events[after:]}

    def serve(self):
        path = os.path.join(self.folder, "core.sock")
        if os.path.exists(path):
            os.unlink(path)
        with socket.socket(socket.AF_UNIX) as door:
            door.bind(path)
            os.chmod(path, 0o600)
            door.listen()
            while True:
                link, _ = door.accept()
                threading.Thread(target=self._answer, args=(link,), daemon=True).start()

    def _answer(self, link):
        with link:
            line = link.makefile().readline()
            if line:
                msg = json.loads(line)
                op = {"start_job": self.start_job, "job_status": self.job_status, "wait_job": self.wait_job, "stream": self.stream, "read": self.read}[msg.pop("op")]
                link.sendall((json.dumps(op(**msg)) + "\n").encode())


# --- MCP bridge ---

# Holds no state on purpose, an agent and its bridge can die together without touching the jobs.
def bridge(folder):
    for line in sys.stdin:
        msg = json.loads(line)
        if "id" not in msg:
            continue
        kind, data = msg.get("method"), msg.get("params") or {}
        if kind == "initialize":
            res = {"protocolVersion": data["protocolVersion"], "capabilities": {"tools": {}}, "serverInfo": {"name": "core", "version": "0"}}
        elif kind == "tools/list":
            res = {"tools": TOOLS}
        elif kind == "tools/call":
            res = {"content": [{"type": "text", "text": json.dumps(call(folder, data["name"], **data["arguments"]))}]}
        else:
            res = {}
        print(json.dumps({"jsonrpc": "2.0", "id": msg["id"], "result": res}), flush=True)


if __name__ == "__main__":
    if sys.argv[1] == "serve":
        Core(sys.argv[2]).serve()
    else:
        bridge(sys.argv[2])
