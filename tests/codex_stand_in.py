#!/usr/bin/env python3
"""
file: tests/codex_stand_in.py
importable: no

Set DESK_CODEX to its path and the core uses it in place of Codex. The first word of a
message chooses what happens. The check before a handoff succeeds unless the project holds a file
named blocked. stream sends an answer in parts, run starts a shell command, quota fails as an
exhausted account and stays exhausted for some seconds, folder names its working folder and its
permissions, account names its settings folder, tool calls a tool of the core with an argument or
with the fields from a JSON file named after @,
die ends the tool, silent never answers and anything else is echoed.

description: Plays the Codex app server without an account, a model or a network.
"""

# NOTE: The message forms were copied from a recorded exchange with Codex 0.177.4. Like the real
# tool, an interruption ends the turn and leaves the command running, and a conversation keeps the
# permissions it was last used with.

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

# Every account keeps its own history, like the real tool.
SETUP = os.environ.get("CODEX_HOME") or os.path.join(os.environ["HOME"], ".codex")
HOME = os.path.join(SETUP, "stand-in")
LIMIT = os.path.join(SETUP, "limit")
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


def limit():
    """Returns when the limit starts over, or nothing while the account is free."""
    if os.path.exists(LIMIT):
        with open(LIMIT) as f:
            end = int(f.read())
        return end if end > time.time() else None


# --- Tools of the core ---

def call(server, name, argument):
    """Starts the bridge the way the real tool does, with a small environment, and calls one tool."""
    env = {"HOME": os.environ["HOME"], "PATH": os.environ["PATH"], **server["env"]}
    bridge = subprocess.Popen([server["command"], *server["args"]], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True, env=env)

    def ask(rid, method, **params):
        bridge.stdin.write(json.dumps({"jsonrpc": "2.0", "id": rid, "method": method, "params": params}) + "\n")
        bridge.stdin.flush()
        return json.loads(bridge.stdout.readline())["result"]

    ask(1, "initialize", protocolVersion="2025-06-18")
    # A tool the agent is not offered is called all the same, the core has to refuse it.
    field = next((t["inputSchema"]["required"] for t in ask(2, "tools/list")["tools"] if t["name"] == name), [])
    fields = dict(zip(field, [argument]))
    if argument.startswith("@"):
        with open(argument[1:]) as f:
            fields = json.load(f)
    result = ask(3, "tools/call", name=name, arguments=fields)
    bridge.stdin.close()
    bridge.wait()
    return result["content"][0]["text"]


# --- Turns ---

# A turn runs beside the reading loop, so a stop request can reach it.
def turn(thread, policy, server, tid, text):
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
    if text.startswith("You are taking over") and ", job " in text:
        say([call(server, "list_jobs", "") + call(server, "start_job", "touch forbidden") + "\nHANDOFF READY"])
    elif text.startswith("You are taking over"):
        say(["No.\nHANDOFF BLOCKED: a file is missing" if os.path.exists("blocked") else f"{policy[0]} {policy[1]}\nHANDOFF READY"])
    elif kind == "stream":
        say((f"part {n} " for n in range(int(rest))), 0.02)
    elif kind == "folder":
        say([f"{os.getcwd()} {policy[0]} {policy[1]}"])
    elif kind == "account":
        say([os.path.basename(SETUP)])
    elif kind == "tool":
        name, _, argument = rest.partition(" ")
        say([call(server, name, argument)])
    elif kind == "die":
        print("the stand-in was told to die", file=sys.stderr, flush=True)
        os._exit(3)
    elif kind == "quota":
        with open(LIMIT, "w") as f:
            f.write(str(int(time.time()) + int(rest or 3)))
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
    used = {"totalTokens": 1000 * len(turns)}
    tell("thread/tokenUsage/updated", tokenUsage={"total": used, "last": used, "modelContextWindow": 10000}, **base)
    tell("turn/completed", threadId=thread, turn={"id": tid, "status": status, "error": error})


# --- Requests ---

def main():
    policies, servers = {}, {}
    for line in sys.stdin:
        msg = json.loads(line)
        rid, method, data = msg.get("id"), msg.get("method"), msg.get("params") or {}
        if method is None:
            answers[rid][1] = msg["result"]["decision"]
            answers[rid][0].set()
        elif method == "initialize":
            send(id=rid, result={"userAgent": "stand-in"})
        elif method == "account/rateLimits/read":
            windows = {"primary": {"usedPercent": 100 if limit() else 40, "windowDurationMins": 300, "resetsAt": limit() or 4102444800}, "secondary": None}
            send(id=rid, result={"rateLimits": {**windows, "planType": os.path.basename(SETUP)}})
        elif method in ("thread/start", "thread/resume"):
            thread = data.get("threadId") or str(uuid.uuid4())
            kept = path(thread) + ".policy"
            policies[thread] = (data.get("approvalPolicy"), data.get("sandbox"))
            if method == "thread/resume" and policies[thread] == (None, None) and os.path.exists(kept):
                with open(kept) as f:
                    policies[thread] = tuple(json.load(f))
            servers[thread] = (data.get("config") or {}).get("mcp_servers.desk")
            if method == "thread/start":
                save(thread, [])
            load(thread)
            with open(kept, "w") as f:
                json.dump(policies[thread], f)
            asks, box = policies[thread]
            send(id=rid, result={"thread": {"id": thread, "turns": []}, "approvalPolicy": asks, "approvalsReviewer": "user", "sandbox": {"type": box}})
            tell("mcpServer/startupStatus/updated", threadId=thread, name="helper", status="failed", error="it did not start")
        elif method == "thread/read":
            send(id=rid, result={"thread": {"id": data["threadId"], "turns": load(data["threadId"])}})
        elif method == "turn/start":
            text, thread, tid = data["input"][0]["text"], data["threadId"], str(uuid.uuid4())
            if text == "silent":
                continue
            if "sandboxPolicy" in data:
                policies[thread] = (data["approvalPolicy"], data["sandboxPolicy"]["type"])
            said = {"type": "userMessage", "id": str(uuid.uuid4()), "clientId": data["clientUserMessageId"]}
            save(thread, load(thread) + [{"id": tid, "items": [said]}])
            stops[tid] = threading.Event()
            send(id=rid, result={"turn": {"id": tid}})
            threading.Thread(target=turn, args=(thread, policies[thread], servers[thread], tid, text), daemon=True).start()
        elif method == "turn/interrupt":
            send(id=rid, result={})
            stops[data["turnId"]].set()


main()
