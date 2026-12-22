"""
file: experiments/03-provider-sessions/trial_wire.py
importable: yes

Start a tool with Wire and exchange JSON messages with it. Trial 04 uses the same connection.

description: Connects to an AI tool that speaks one JSON message per line.
"""

# NOTE: Environment variables of a surrounding Claude session are removed, otherwise a nested
# tool would believe it belongs to that session.

import json
import os
import queue
import subprocess
import threading
import time

LIMIT = 40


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
