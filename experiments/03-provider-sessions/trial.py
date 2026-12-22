"""
file: experiments/03-provider-sessions/trial.py
importable: no

Run it as python3 trial.py followed by codex, claude or agy. Naming steps after the tool
runs only those, and resume needs stream in the same run. It uses the signed-in account
of that tool and spends a small amount of quota.

description: Checks whether an AI tool can stream, ask for approval, stop and resume through its structured interface.
"""

# NOTE: Every tool works in its own temporary folder. Sessions still land in the tool's
# normal history, so their IDs are printed at the end and can be removed by hand.
#
# XXX: The Claude control messages are the ones its SDK exchanges with the CLI. They are
# not described in the command help, so a CLI update can change them without notice.

import json
import os
import queue
import subprocess
import sys
import tempfile
import threading
import time

LIMIT = 40
WORD = "marble-42"


# --- Connection ---

# One JSON message per line in both directions, which all three tools share.
class Wire:
    def __init__(self, cmd, cwd, log):
        env = {k: v for k, v in os.environ.items() if not k.startswith("CLAUDE")}
        self.proc = subprocess.Popen(cmd, cwd=cwd, env=env, text=True, stdin=subprocess.PIPE,
                                     stdout=subprocess.PIPE, stderr=subprocess.DEVNULL)
        self.log = log
        self.inbox = queue.Queue()
        self.last = 0
        threading.Thread(target=self._read, daemon=True).start()

    # A None in the queue marks the end of the output.
    def _read(self):
        for line in self.proc.stdout:
            self.log.write("< " + line)
            try:
                self.inbox.put(json.loads(line))
            except ValueError:
                pass
        self.inbox.put(None)

    def send(self, msg):
        line = json.dumps(msg)
        self.log.write("> " + line + "\n")
        self.proc.stdin.write(line + "\n")
        self.proc.stdin.flush()

    def next(self, end):
        msg = self.inbox.get(timeout=max(0.1, end - time.time()))
        if msg is None:
            raise EOFError("the tool closed its output")
        return msg

    def request(self, method, params):
        self.last += 1
        self.send({"jsonrpc": "2.0", "id": self.last, "method": method, "params": params})
        return self.last

    # Used only before a turn starts, so skipped notifications do not matter.
    def call(self, method, params):
        rid, end = self.request(method, params), time.time() + LIMIT
        while True:
            msg = self.next(end)
            if msg.get("id") == rid and "method" not in msg:
                if "error" in msg:
                    raise RuntimeError(json.dumps(msg["error"])[:300])
                return msg["result"]

    def close(self):
        self.proc.kill()
        self.proc.wait()


# What one turn produced, in the same shape for every tool.
class Turn:
    def __init__(self):
        self.text = ""
        self.parts = 0
        self.asked = 0
        self.status = None
        self.stop_time = None


# --- Adapters ---

class Codex:
    def __init__(self, cwd, log, session=None):
        self.wire = Wire(["codex", "app-server"], cwd, log)
        self.wire.call("initialize", {"clientInfo": {"name": "provider_trial", "title": "Provider trial", "version": "0"}, "capabilities": None})
        self.wire.send({"method": "initialized"})
        # untrusted asks before commands, whatever the user's own configuration says.
        opts = {"cwd": cwd, "approvalPolicy": "untrusted", "sandbox": "workspace-write", "approvalsReviewer": "user"}
        if session:
            opts["threadId"] = session
        res = self.wire.call("thread/resume" if session else "thread/start", opts)
        self.session = res["thread"]["id"]

    def ask(self, text, allow=True, stop_after=None):
        turn, end, stop, began = Turn(), time.time() + LIMIT, None, None
        rid = self.wire.request("turn/start", {"threadId": self.session, "effort": "low", "input": [{"type": "text", "text": text, "text_elements": []}]})
        tid = None
        while True:
            if stop_after and tid and began and not stop and time.time() - began > stop_after:
                stop = time.time()
                self.wire.request("turn/interrupt", {"threadId": self.session, "turnId": tid})
            try:
                msg = self.wire.next(min(end, time.time() + 0.5))
            except queue.Empty:
                if time.time() > end:
                    raise
                continue
            kind, data = msg.get("method", ""), msg.get("params") or {}
            if msg.get("id") == rid and not kind:
                if "error" in msg:
                    raise RuntimeError(json.dumps(msg["error"])[:300])
                tid = msg["result"]["turn"]["id"]
            elif kind == "item/agentMessage/delta":
                turn.parts += 1
                turn.text += data["delta"]
            elif kind.endswith("requestApproval"):
                turn.asked += 1
                began = time.time()
                self.wire.send({"id": msg["id"], "result": {"decision": "accept" if allow else "decline"}})
            elif kind == "turn/completed":
                turn.status = data["turn"]["status"]
                turn.stop_time = stop and time.time() - stop
                return turn


class Claude:
    def __init__(self, cwd, log, session=None):
        # The user's settings are skipped, otherwise their own allow rules hide the approval step.
        cmd = ["claude", "-p", "--input-format", "stream-json", "--output-format", "stream-json", "--verbose",
               "--include-partial-messages", "--permission-prompt-tool", "stdio", "--permission-mode", "manual",
               "--setting-sources", "project", "--strict-mcp-config", "--model", "haiku"]
        self.wire = Wire(cmd + (["--resume", session] if session else []), cwd, log)
        self.session = session

    def ask(self, text, allow=True, stop_after=None):
        turn, end, stop, began = Turn(), time.time() + LIMIT, None, None
        self.wire.send({"type": "user", "message": {"role": "user", "content": text}})
        while True:
            if stop_after and began and not stop and time.time() - began > stop_after:
                stop = time.time()
                self.wire.send({"type": "control_request", "request_id": "stop", "request": {"subtype": "interrupt"}})
            try:
                msg = self.wire.next(min(end, time.time() + 0.5))
            except queue.Empty:
                if time.time() > end:
                    raise
                continue
            self.session = msg.get("session_id") or self.session
            kind = msg.get("type")
            if kind == "stream_event":
                delta = msg["event"].get("delta", {})
                if delta.get("type") == "text_delta":
                    turn.parts += 1
                    turn.text += delta["text"]
            elif kind == "assistant" and any(c["type"] == "tool_use" for c in msg["message"]["content"]):
                began = time.time()
            elif kind == "control_request" and msg["request"]["subtype"] == "can_use_tool":
                turn.asked += 1
                began = time.time()
                answer = {"behavior": "allow", "updatedInput": msg["request"]["input"]} if allow else {"behavior": "deny", "message": "The user declined."}
                self.wire.send({"type": "control_response", "response": {"subtype": "success", "request_id": msg["request_id"], "response": answer}})
            elif kind == "result":
                turn.status = msg["subtype"]
                turn.stop_time = stop and time.time() - stop
                return turn


class Agy:
    def __init__(self, cwd, log, session=None):
        self.wire = Wire(["agy", "acp"], cwd, log)
        self.caps = self.wire.call("initialize", {"protocolVersion": 1, "clientCapabilities": {}})
        opts = {"cwd": cwd, "mcpServers": []}
        if session:
            self.wire.call("session/load", {**opts, "sessionId": session})
        self.session = session or self.wire.call("session/new", opts)["sessionId"]

    def ask(self, text, allow=True, stop_after=None):
        turn, end, stop, began = Turn(), time.time() + LIMIT, None, None
        rid = self.wire.request("session/prompt", {"sessionId": self.session, "prompt": [{"type": "text", "text": text}]})
        while True:
            if stop_after and began and not stop and time.time() - began > stop_after:
                stop = time.time()
                self.wire.send({"jsonrpc": "2.0", "method": "session/cancel", "params": {"sessionId": self.session}})
            try:
                msg = self.wire.next(min(end, time.time() + 0.5))
            except queue.Empty:
                if time.time() > end:
                    raise
                continue
            kind, data = msg.get("method"), msg.get("params") or {}
            if msg.get("id") == rid and not kind:
                if "error" in msg:
                    raise RuntimeError(json.dumps(msg["error"])[:300])
                turn.status = msg["result"]["stopReason"]
                turn.stop_time = stop and time.time() - stop
                return turn
            if kind == "session/update":
                step = data["update"]
                if step["sessionUpdate"] == "agent_message_chunk":
                    turn.parts += 1
                    turn.text += step["content"].get("text", "")
                elif step["sessionUpdate"] == "tool_call":
                    began = began or time.time()
            elif kind == "session/request_permission":
                turn.asked += 1
                began = time.time()
                want = "allow_once" if allow else "reject_once"
                pick = next(o["optionId"] for o in data["options"] if o["kind"] == want)
                self.wire.send({"jsonrpc": "2.0", "id": msg["id"], "result": {"outcome": {"outcome": "selected", "optionId": pick}}})


# --- Checks ---

# A command left behind after a stop is the failure this looks for.
def alive(mark):
    return subprocess.run(["pgrep", "-f", mark], capture_output=True).returncode == 0


# Each check reports its own failure so that one missing feature does not hide the others.
def run(name, wanted):
    tool = {"codex": Codex, "claude": Claude, "agy": Agy}[name]
    cwd = tempfile.mkdtemp(prefix=f"trial-{name}-")
    path = lambda f: os.path.exists(os.path.join(cwd, f))
    nap = {"codex": "sleep 41.7", "claude": "sleep 42.7", "agy": "sleep 43.7"}[name]
    with open(os.path.join(cwd, "..", f"trial-{name}.log"), "w", buffering=1) as log:
        link = tool(cwd, log)

        def check(label, step):
            began = time.time()
            try:
                note = step()
            except Exception as err:
                note = f"FAILED {type(err).__name__} {err}"
            print(f"{name:7}{label:9}{time.time() - began:5.1f}s  {note}", flush=True)

        def stream():
            t = link.ask(f"Remember the word {WORD}. Then count from one to thirty in words. Do not use tools.")
            return f"parts={t.parts} status={t.status}"

        def decline():
            t = link.ask("Run this shell command once: touch declined.txt . If it is refused, stop and say so.", allow=False)
            return f"asked={t.asked} file_exists={path('declined.txt')} status={t.status}"

        def accept():
            t = link.ask("Run this shell command once: touch accepted.txt")
            return f"asked={t.asked} file_exists={path('accepted.txt')} status={t.status}"

        def stop():
            t = link.ask(f"Run this shell command in the foreground: {nap}", stop_after=4)
            time.sleep(1)
            soon = alive(nap)
            time.sleep(5)
            took = "none" if t.stop_time is None else f"{t.stop_time:.1f}s"
            return f"asked={t.asked} stopped_in={took} status={t.status} alive_after_1s={soon} after_6s={alive(nap)}"

        def resume():
            nonlocal link
            link.wire.close()
            link = tool(cwd, log, link.session)
            t = link.ask("Which word did I ask you to remember? Answer with the word only.")
            return f"remembered={WORD in t.text} status={t.status}"

        for label, step in (("stream", stream), ("decline", decline), ("accept", accept), ("stop", stop), ("resume", resume)):
            if not wanted or label in wanted:
                check(label, step)
        print(f"{name:7}session  {link.session} folder {cwd}")
        link.wire.close()


if __name__ == "__main__":
    run(sys.argv[1], sys.argv[2:])
