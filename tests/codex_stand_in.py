#!/usr/bin/env python3
"""
file: tests/codex_stand_in.py
importable: no

Set WORKSPACE_CODEX to its path and the core uses it in place of Codex. The first word of a
message chooses what happens. stream sends an answer in parts, run starts a shell command, quota
fails as an exhausted account, folder names
its working folder and its permissions, die ends the tool, silent never answers and anything else is echoed.

description: Plays the Codex app server without an account, a model or a network.
"""

# NOTE: The message forms were copied from a recorded exchange with Codex 0.177.4. Like the real
# tool, an interruption ends the turn and leaves the command running.

import json
import os
import subprocess
import sys
import threading
import time
import uuid

if "--version" in sys.argv:
    print("codex-cli 0.177.4")
    sys.exit()

HOME = os.path.join(os.environ["HOME"], "stand-in")
lock = threading.Lock()
answers, stops = {}, {}


# --- Messages ---

def send(**message):
    with lock:
        print(json.dumps(message), flush=True)


def tell(method, **params):
    send(method=method, params=params)


# --- History ---

def path(thread):
    return os.path.join(HOME, thread + ".json")


def load(thread):
    with open(path(thread)) as f:
        return json.load(f)


def save(thread, turns):
    os.makedirs(HOME, exist_ok=True)
    with open(path(thread) + ".new", "w") as f:
        json.dump(turns, f)
    os.replace(path(thread) + ".new", path(thread))


# --- Turns ---

# A turn runs beside the reading loop, so a stop request can reach it.
def turn(thread, policy, tid, text):
    base = {"threadId": thread, "turnId": tid}
    turns = load(thread)
    kind, _, rest = text.partition(" ")
    status, error, asked = "completed", None, None

    def say(parts, pause=0.0):
        item = "msg_" + uuid.uuid4().hex
        tell("item/started", item={"type": "agentMessage", "id": item, "text": ""}, **base)
        full = ""
        for part in parts:
            if stops[tid].wait(pause):
                return
            full += part
            tell("item/agentMessage/delta", itemId=item, delta=part, **base)
        done = {"type": "agentMessage", "id": item, "text": full}
        turns[-1]["items"].append(done)
        save(thread, turns)
        tell("item/completed", item=done, **base)

    tell("turn/started", threadId=thread, turn={"id": tid})
    if kind == "stream":
        say((f"part {n} " for n in range(int(rest))), 0.02)
    elif kind == "folder":
        say([f"{os.getcwd()} {policy[0]} {policy[1]}"])
    elif kind == "die":
        print("the stand-in was told to die", file=sys.stderr, flush=True)
        os._exit(3)
    elif kind == "quota":
        status, error = "failed", {"message": "You have hit your usage limit.", "codexErrorInfo": "usageLimitExceeded"}
    elif kind == "run":
        say(["Running it."])
        item = {"type": "commandExecution", "id": "exec-" + uuid.uuid4().hex, "command": rest, "status": "inProgress"}
        tell("item/started", item=item, **base)
        if policy[0] == "untrusted":
            asked = "ask-" + item["id"]
            answers[asked] = [threading.Event(), None]
            send(id=asked, method="item/commandExecution/requestApproval", params={**base, "itemId": item["id"], "command": rest, "cwd": os.getcwd()})
            while not answers[asked][0].wait(0.02) and not stops[tid].is_set():
                pass
        if asked and answers[asked][1] != "accept":
            tell("item/completed", item={**item, "status": "declined"}, **base)
        else:
            job = subprocess.Popen(["sh", "-c", rest], stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, start_new_session=True)
            while job.poll() is None and not stops[tid].is_set():
                time.sleep(0.02)
            if job.poll() is not None:
                out = job.stdout.read()
                tell("item/commandExecution/outputDelta", itemId=item["id"], delta=out, **base)
                done = {**item, "status": "failed" if job.returncode else "completed", "aggregatedOutput": out, "exitCode": job.returncode}
                turns[-1]["items"].append(done)
                save(thread, turns)
                tell("item/completed", item=done, **base)
    else:
        say(["You said: ", text])
    if stops[tid].is_set():
        status = "interrupted"
    tell("turn/completed", threadId=thread, turn={"id": tid, "status": status, "error": error})


# --- Requests ---

def main():
    policies = {}
    for line in sys.stdin:
        msg = json.loads(line)
        rid, method, data = msg.get("id"), msg.get("method"), msg.get("params") or {}
        if method is None:
            answers[rid][1] = msg["result"]["decision"]
            answers[rid][0].set()
        elif method == "initialize":
            send(id=rid, result={"userAgent": "stand-in"})
        elif method in ("thread/start", "thread/resume"):
            thread = data.get("threadId") or str(uuid.uuid4())
            policies[thread] = (data.get("approvalPolicy"), data.get("sandbox"))
            if method == "thread/start":
                save(thread, [])
            load(thread)
            send(id=rid, result={"thread": {"id": thread, "turns": []}})
            tell("mcpServer/startupStatus/updated", threadId=thread, name="helper", status="failed", error="it did not start")
        elif method == "thread/read":
            send(id=rid, result={"thread": {"id": data["threadId"], "turns": load(data["threadId"])}})
        elif method == "turn/start":
            text, thread, tid = data["input"][0]["text"], data["threadId"], str(uuid.uuid4())
            if text == "silent":
                continue
            said = {"type": "userMessage", "id": str(uuid.uuid4()), "clientId": data["clientUserMessageId"]}
            save(thread, load(thread) + [{"id": tid, "items": [said]}])
            stops[tid] = threading.Event()
            send(id=rid, result={"turn": {"id": tid}})
            threading.Thread(target=turn, args=(thread, policies[thread], tid, text), daemon=True).start()
        elif method == "turn/interrupt":
            send(id=rid, result={})
            stops[data["turnId"]].set()


main()
