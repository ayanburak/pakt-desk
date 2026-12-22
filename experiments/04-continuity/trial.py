"""
file: experiments/04-continuity/trial.py
importable: no

Run it as python3 trial.py followed by local, codex, claude or native. local needs no AI tool.
codex hands a task from the first Codex account to the second, claude hands it to Claude Code.
native checks what happens to a command that Claude Code started by itself.

description: Checks whether running work survives a client crash, a core crash and a change of agent.
"""

# XXX: The handoff is triggered by an interruption, not by a real exhausted quota. The message
# a tool sends at that moment still has to be captured when it happens for real.

import json
import os
import queue
import shutil
import signal
import subprocess
import sys
import tempfile
import time

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "03-provider-sessions"))

from core import call
from trial_wire import Wire

LIMIT = 60
TICKS = 25
MESSAGE = (f"Start ./job.sh once with the start_job tool. When it has finished, write the number of lines in ticks.txt "
           f"to result.txt. Reference: Çınar-7_%q.")


# --- Setup ---

# The socket path has a short length limit, so everything lives in the runtime folder.
def setup():
    folder = tempfile.mkdtemp(prefix="trial04-", dir=os.environ["XDG_RUNTIME_DIR"])
    os.mkdir(os.path.join(folder, "work"))
    path = os.path.join(folder, "work", "job.sh")
    with open(path, "w") as f:
        f.write(f"#!/bin/sh\necho start >> starts.txt\nfor i in $(seq 1 {TICKS}); do echo $i >> ticks.txt; sleep 1; done\n")
    os.chmod(path, 0o755)
    return folder


def start_core(folder):
    core = subprocess.Popen([sys.executable, "-B", os.path.join(HERE, "core.py"), "serve", folder])
    wait(lambda: call(folder, "read", after=0), 5)
    return core


# Retries until the step gives a true value, errors count as not ready yet.
def wait(step, limit):
    end = time.time() + limit
    while time.time() < end:
        try:
            if value := step():
                return value
        except (OSError, ValueError):
            pass
        time.sleep(0.1)
    raise TimeoutError("nothing happened in time")


def lines(folder, name):
    path = os.path.join(folder, "work", name)
    if not os.path.exists(path):
        return []
    with open(path) as f:
        return f.read().split()


def report(label, ok, note=""):
    print(f"{'PASS' if ok else 'FAIL'}  {label}  {note}", flush=True)


# --- Agents ---

class Codex:
    def __init__(self, folder, home, log):
        self.work = os.path.join(folder, "work")
        self.wire = Wire(["env", f"CODEX_HOME={os.path.expanduser(home)}", "codex", "app-server"], self.work, log)
        self.wire.call("initialize", {"clientInfo": {"name": "continuity_trial", "title": "Continuity trial", "version": "0"}, "capabilities": None})
        self.wire.send({"method": "initialized"})
        # The user's own servers only slow the start down here, so they stay off for this session.
        conf = {f"mcp_servers.{n}.enabled": False for n in ("playwright", "blender", "godot-ai")}
        conf["mcp_servers.core"] = {"command": sys.executable, "args": ["-B", os.path.join(HERE, "core.py"), "bridge", folder], "default_tools_approval_mode": "approve"}
        res = self.wire.call("thread/start", {"cwd": self.work, "approvalPolicy": "never", "sandbox": "read-only", "config": conf})
        self.session = res["thread"]["id"]

    def begin(self, text, write):
        policy = {"type": "workspaceWrite", "writableRoots": [self.work], "networkAccess": False, "excludeTmpdirEnvVar": False, "excludeSlashTmp": False} if write else {"type": "readOnly", "networkAccess": False}
        self.text = ""
        self.turn = self.wire.call("turn/start", {"threadId": self.session, "effort": "low", "sandboxPolicy": policy, "input": [{"type": "text", "text": text, "text_elements": []}]})["turn"]["id"]

    def finish(self):
        end = time.time() + LIMIT
        while True:
            msg = self.wire.next(end)
            kind, data = msg.get("method", ""), msg.get("params") or {}
            if kind == "item/completed" and data["item"]["type"] == "agentMessage":
                self.text = data["item"]["text"]
            elif kind == "mcpServer/elicitation/request":
                self.wire.send({"id": msg["id"], "result": {"action": "accept", "content": {}}})
            elif kind == "turn/completed":
                return data["turn"]["status"]

    def stop(self):
        self.wire.call("turn/interrupt", {"threadId": self.session, "turnId": self.turn})


class Claude:
    def __init__(self, folder, home, log):
        conf = {"mcpServers": {"core": {"command": sys.executable, "args": ["-B", os.path.join(HERE, "core.py"), "bridge", folder]}}}
        self.wire = Wire(["claude", "-p", "--input-format", "stream-json", "--output-format", "stream-json", "--verbose",
                          "--permission-prompt-tool", "stdio", "--permission-mode", "manual", "--setting-sources", "project",
                          "--strict-mcp-config", "--mcp-config", json.dumps(conf), "--model", "haiku"], os.path.join(folder, "work"), log)
        self.session = None

    def begin(self, text, write):
        self.write, self.text = write, ""
        self.wire.send({"type": "user", "message": {"role": "user", "content": text}})

    def finish(self):
        end = time.time() + LIMIT
        while True:
            msg = self.wire.next(end)
            self.session = msg.get("session_id") or self.session
            if msg.get("type") == "control_request":
                ask = msg["request"]
                ok = self.write or ask.get("tool_name") == "mcp__core__job_status"
                answer = {"behavior": "allow", "updatedInput": ask["input"]} if ok else {"behavior": "deny", "message": "Verification only, changes are not allowed yet."}
                self.wire.send({"type": "control_response", "response": {"subtype": "success", "request_id": msg["request_id"], "response": answer}})
            elif msg.get("type") == "result":
                self.text = msg.get("result", "")
                return msg["subtype"]


# --- Checks ---

def local():
    folder = setup()
    core = start_core(folder)
    try:
        # The client reads a few events and then dies without saying goodbye.
        code = f"import sys,time; sys.path.insert(0,{HERE!r}); from core import call; call({folder!r},'stream',count=30); call({folder!r},'start_job',command='./job.sh'); time.sleep(60)"
        client = subprocess.Popen([sys.executable, "-B", "-c", code])
        wait(lambda: lines(folder, "starts.txt"), 5)
        seen = len(call(folder, "read", after=0)["events"])
        client.kill()
        client.wait()
        time.sleep(3)
        rest = [e["seq"] for e in call(folder, "read", after=seen)["events"]]
        report("client crash keeps the turn", rest == list(range(seen + 1, 31)), f"seen={seen} recovered={len(rest)}")
        report("client crash keeps the job", call(folder, "job_status", id="job-1")["state"] == "running")
        core.kill()
        core.wait()
        before = len(lines(folder, "ticks.txt"))
        time.sleep(2)
        report("core crash keeps the job", len(lines(folder, "ticks.txt")) > before)
        core = start_core(folder)
        report("restarted core finds the job", call(folder, "job_status", id="job-1")["state"] == "running")
        end = wait(lambda: (s := call(folder, "job_status", id="job-1"))["state"] == "finished" and s, TICKS + 10)
        ticks = lines(folder, "ticks.txt")
        report("job ran exactly once", len(lines(folder, "starts.txt")) == 1 and ticks == [str(i) for i in range(1, TICKS + 1)], f"exit_code={end['exit_code']} ticks={len(ticks)}")
    finally:
        core.kill()
        shutil.rmtree(folder)


def handoff(target):
    folder = setup()
    core = start_core(folder)
    old = new = None
    with open(os.path.join(tempfile.gettempdir(), f"trial04-{target}.log"), "w", buffering=1) as log:
        try:
            old = Codex(folder, "~/.codex", log)
            old.begin(MESSAGE, write=True)
            wait(lambda: lines(folder, "starts.txt"), LIMIT)
            old.stop()
            report("first agent interrupted", True, f"session={old.session}")
            job = next(iter(json.load(open(os.path.join(folder, "jobs.json")))))
            began = time.time()
            new = Codex(folder, "~/.codex-2", log) if target == "codex" else Claude(folder, None, log)
            note = {"last_user_message": MESSAGE, "completed": [f"started ./job.sh as {job}"], "pending": ["wait for the job", "write result.txt"], "uncertain": []}
            new.begin("You are taking over a task from another agent. Verify only and change nothing. Checkpoint: " + json.dumps(note, ensure_ascii=False) +
                      " Check the actual job with job_status. Reply only with JSON containing job_id, job_state and last_user_message copied exactly.", write=False)
            new.finish()
            raw = new.text[new.text.find("{"):new.text.rfind("}") + 1]
            seen = json.loads(raw) if raw else {}
            good = seen.get("job_id") == job and seen.get("job_state") == "running" and seen.get("last_user_message") == MESSAGE
            report("incoming agent verified the state", good, f"seconds={time.time() - began:.1f} job_state={seen.get('job_state')} message_exact={seen.get('last_user_message') == MESSAGE}")
            report("nothing changed during verification", not lines(folder, "result.txt") and len(lines(folder, "starts.txt")) == 1)
            old.wire.close()
            report("job survives the first agent", call(folder, "job_status", id=job)["state"] in ("running", "finished"))
            new.begin("You now control the task. Continue from the checkpoint and finish the pending work. Do not start the job again.", write=True)
            state = new.finish()
            # An agent may stop early and expect to be woken, so the core does that once.
            if not lines(folder, "result.txt"):
                wait(lambda: call(folder, "job_status", id=job)["state"] == "finished", TICKS + 5)
                report("agent waited by itself", False, "woken by the core after the job ended")
                new.begin("The job has finished. Finish the pending work.", write=True)
                state = new.finish()
            result, starts = lines(folder, "result.txt"), len(lines(folder, "starts.txt"))
            report("task finished once", result[:1] == [str(TICKS)] and starts == 1, f"result={result} starts={starts} status={state} session={new.session}")
        finally:
            for agent in (old, new):
                if agent:
                    agent.wire.close()
            core.kill()
            shutil.rmtree(folder)


def native():
    folder = setup()
    alive = lambda: subprocess.run(["pgrep", "-f", "sleep 44.7"], capture_output=True).returncode == 0
    with open(os.path.join(tempfile.gettempdir(), "trial04-native.log"), "w", buffering=1) as log:
        agent = Claude(folder, None, log)
        try:
            agent.begin("Run this shell command in the foreground: sleep 44.7", write=True)
            wait(alive, LIMIT)
            agent.wire.close()
            time.sleep(2)
            print(f"INFO  command started by Claude Code after its process was killed  alive={alive()}", flush=True)
        finally:
            agent.wire.close()
            shutil.rmtree(folder)


if __name__ == "__main__":
    what = sys.argv[1]
    local() if what == "local" else native() if what == "native" else handoff(what)
