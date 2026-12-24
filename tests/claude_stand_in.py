#!/usr/bin/env python3
"""
file: tests/claude_stand_in.py
importable: no

Set DESK_CLAUDE to its path and the core uses it in place of Claude Code. run starts a shell
command, the check before a handoff names its tools and succeeds, tools names the options it was started with, silent never answers and anything else is echoed.

description: Plays the streaming interface of Claude Code without an account, a model or a network.
"""

# NOTE: The message forms were copied from a recorded exchange with Claude Code 2.1.356.

import json
import os
import subprocess
import sys
import threading
import time
import uuid

if "--version" in sys.argv:
    print("2.1.356 (Claude Code)")
    sys.exit()

options = dict(zip(sys.argv, sys.argv[1:]))
session = options.get("--resume") or options.get("--session-id")
setup = os.environ.get("CLAUDE_CONFIG_DIR") or os.path.join(os.environ["HOME"], ".claude")
folder = os.path.join(setup, "projects", os.getcwd().replace("/", "-"))
transcript = os.path.join(folder, f"{session}.jsonl")
if "--resume" in options and not os.path.exists(transcript):
    sys.exit("No conversation found")
asks = "ask" in json.loads(options.get("--settings", "{}")).get("permissions", {})
stop, answers = threading.Event(), {}


def send(**message):
    print(json.dumps({**message, "session_id": session}), flush=True)


def keep(**record):
    os.makedirs(folder, exist_ok=True)
    with open(transcript, "a") as file:
        file.write(json.dumps({**record, "isSidechain": False}) + "\n")


def message(block):
    mid = "msg_" + uuid.uuid4().hex
    send(type="stream_event", event={"type": "message_start", "message": {"id": mid}}, parent_tool_use_id=None)
    if block["type"] == "text":
        send(type="stream_event", event={"type": "content_block_start", "index": 0, "content_block": {"type": "text", "text": ""}}, parent_tool_use_id=None)
        for letter in block["text"]:
            send(type="stream_event", event={"type": "content_block_delta", "index": 0, "delta": {"type": "text_delta", "text": letter}}, parent_tool_use_id=None)
    whole = {"id": mid, "role": "assistant", "model": "stand-in", "content": [block], "usage": {"input_tokens": 500, "output_tokens": 100}}
    send(type="assistant", message=whole, parent_tool_use_id=None)
    keep(type="assistant", message=whole)


def run(command):
    tid = "toolu_" + uuid.uuid4().hex
    message({"type": "tool_use", "id": tid, "name": "Bash", "input": {"command": command}})
    allowed = True
    if asks:
        rid = str(uuid.uuid4())
        answers[rid] = [threading.Event(), None]
        send(type="control_request", request_id=rid, request={"subtype": "can_use_tool", "tool_name": "Bash", "input": {"command": command}, "tool_use_id": tid})
        while not answers[rid][0].wait(0.02) and not stop.is_set():
            pass
        allowed = answers[rid][1] == "allow"
    out, bad = "declined", True
    if allowed:
        job = subprocess.Popen(["sh", "-c", command], stdout=subprocess.PIPE, text=True, start_new_session=True, env={**os.environ, "CLAUDE_CODE_CHILD_SESSION": "1"})
        while job.poll() is None and not stop.is_set():
            time.sleep(0.02)
        if job.poll() is None:
            return
        out, bad = job.stdout.read(), job.returncode != 0
    result = {"role": "user", "content": [{"type": "tool_result", "tool_use_id": tid, "content": out, "is_error": bad}]}
    send(type="user", message=result, parent_tool_use_id=None)
    keep(type="user", uuid=str(uuid.uuid4()), message=result)


def turn(said):
    text = said["message"]["content"]
    keep(type="user", uuid=said["uuid"], message=said["message"])
    send(**{**said, "isReplay": True})
    send(type="system", subtype="init", mcp_servers=[{"name": "helper", "status": "failed"}])
    kind, _, rest = text.partition(" ")
    if text.startswith("You are taking over"):
        message({"type": "text", "text": f"{options.get('--tools', 'all')}\nHANDOFF READY"})
    elif kind == "run":
        message({"type": "text", "text": "Running it."})
        run(rest)
    elif kind == "tools":
        message({"type": "text", "text": f"{os.getcwd()} {options.get('--tools', 'all')!r}"})
    else:
        message({"type": "text", "text": "You said: " + text})
    failed = stop.is_set()
    send(type="result", subtype="error_during_execution" if failed else "success", is_error=failed, modelUsage={"stand-in": {"contextWindow": 10000}})


for line in sys.stdin:
    data = json.loads(line)
    if data["type"] == "user":
        if data["message"]["content"] != "silent":
            stop.clear()
            threading.Thread(target=turn, args=(data,), daemon=True).start()
    elif data["type"] == "control_response":
        answer = data["response"]
        answers[answer["request_id"]][1] = answer["response"]["behavior"]
        answers[answer["request_id"]][0].set()
    else:
        if data["request"]["subtype"] == "interrupt":
            stop.set()
        limits = {"five_hour": {"utilization": 12.4, "resets_at": "2100-01-01T00:00:00+00:00"}, "seven_day": None}
        said = {"subscription_type": os.path.basename(setup), "rate_limits": limits} if data["request"]["subtype"] == "get_usage" else {}
        send(type="control_response", response={"subtype": "success", "request_id": data["request_id"], "response": said})
