#!/usr/bin/env python3
"""
file: tests/antigravity_stand_in.py
importable: no

Set WORKSPACE_ANTIGRAVITY to its path and the core uses it in place of Antigravity. run starts a
shell command, tools names its folder and extra instructions, silent never answers and anything
else is echoed.

description: Plays the protocol server of Antigravity without an account, a model or a network.
"""

# NOTE: The message forms were copied from a recorded exchange with Antigravity 1.6.2.

import json
import os
import subprocess
import sys
import threading
import time
import uuid

if "--version" in sys.argv:
    print("1.6.2")
    sys.exit()

HOME = os.path.join(os.environ["HOME"], "antigravity")
stop, answers, extra = threading.Event(), {}, {}


def send(**message):
    print(json.dumps({"jsonrpc": "2.0", **message}), flush=True)


def update(session, update_kind, **body):
    entry = {"sessionUpdate": update_kind, **body}
    send(method="session/update", params={"sessionId": session, "update": entry})
    return entry


def keep(session, entry):
    os.makedirs(HOME, exist_ok=True)
    with open(os.path.join(HOME, session), "a") as file:
        file.write(json.dumps(entry) + "\n")


def say(session, text):
    step = "step-" + uuid.uuid4().hex
    for part in (text[:4], text[4:]):
        keep(session, update(session, "agent_message_chunk", messageId=step, content={"type": "text", "text": part}))


def run(session, command):
    call = {"toolCallId": "call_" + uuid.uuid4().hex, "name": "run_command", "kind": "execute", "title": command, "rawInput": {"CommandLine": command}}
    update(session, "tool_call", status="pending", **call)
    rid = str(uuid.uuid4())
    answers[rid] = [threading.Event(), None]
    options = [{"optionId": "yes", "kind": "allow_once", "name": "Allow"}, {"optionId": "no", "kind": "reject_once", "name": "Deny"}]
    send(id=rid, method="session/request_permission", params={"sessionId": session, "toolCall": call, "options": options})
    answers[rid][0].wait()
    if answers[rid][1] != {"outcome": "selected", "optionId": "yes"}:
        update(session, "tool_call_update", status="failed", rawOutput={"output": "declined"}, **call)
        return
    job = subprocess.Popen(["sh", "-c", command], stdout=subprocess.PIPE, text=True, start_new_session=True, env={**os.environ, "ANTIGRAVITY_AGENT": "1"})
    while job.poll() is None and not stop.is_set():
        time.sleep(0.02)
    if job.poll() is not None:
        keep(session, {**update(session, "tool_call_update", status="completed", rawOutput={"output": job.stdout.read()}, **call), "sessionUpdate": "tool_call"})


def turn(rid, session, text):
    keep(session, {"sessionUpdate": "user_message_chunk", "content": {"type": "text", "text": text}})
    kind, _, rest = text.partition(" ")
    if kind == "run":
        say(session, "Running it.")
        run(session, rest)
    elif kind == "tools":
        say(session, f"{os.getcwd()} {'side question' in extra.get(session, '')}")
    else:
        say(session, "You said: " + text)
    send(id=rid, result={"stopReason": "cancelled" if stop.is_set() else "end_turn"})


for line in sys.stdin:
    data = json.loads(line)
    rid, method, params = data.get("id"), data.get("method"), data.get("params", {})
    session = params.get("sessionId")
    if method is None:
        answers[rid][1] = data["result"]["outcome"]
        answers[rid][0].set()
    elif method == "session/new":
        session = str(uuid.uuid4())
        extra[session] = params.get("_meta", {}).get("antigravity", {}).get("systemPrompt", {}).get("append", "")
        send(id=rid, result={"sessionId": session})
        update(session, "available_commands_update", availableCommands=[])
    elif method == "session/load":
        with open(os.path.join(HOME, session)) as file:
            for entry in file:
                body = json.loads(entry)
                update(session, body.pop("sessionUpdate"), **body)
        send(id=rid, result={})
    elif method == "session/prompt":
        # The real tool still reports settings here, before it takes the prompt.
        update(session, "config_option_update", configOptions=[])
        if params["prompt"][0]["text"] != "silent":
            stop.clear()
            threading.Thread(target=turn, args=(rid, session, params["prompt"][0]["text"]), daemon=True).start()
    elif method == "session/cancel":
        stop.set()
    else:
        send(id=rid, result={})
