# Trial 03: provider sessions

## Question

The product depends on controlling three AI tools without reading their terminal screens. This trial checks whether each tool can stream a response, ask for approval, stop a running command and resume after its process closes.

## Result

All three tools support the basic session flow. Stopping a turn does not always stop its command, so the core must verify processes itself.

| Check | Codex CLI 0.177.4 | Claude Code 2.1.355 | Antigravity CLI 1.6.1 |
|---|---|---|---|
| Interface | `codex app-server` | `claude -p` with streaming JSON | `agy acp` |
| Streaming | 74 parts | 23 and 27 parts | 5 parts |
| Declined command | Did not run | Did not run | Did not run |
| Approved command | Ran | Ran | Ran |
| Stop | Turn ended at once, command kept running | Turn and command ended | Turn and command ended |
| Resume in a new process | Remembered the earlier word | Remembered the earlier word | Remembered the earlier word |

## Findings

The command started by Codex was still running six seconds after the interruption. It also outlived the app server process. The generated protocol did not reveal a dedicated operation for ending it. This helps a job survive an agent change, but a stop button must find and end the process separately.

Claude ran a harmless waiting command without asking. An approval count is therefore not a complete record of executed commands. The tool call event must be recorded as well.

Codex starts the MCP servers from the user's configuration for each session. One server took sixty seconds to fail during the first run. The interface must show this delay and keep it separate from model response time.

The first run ended before resume completed. Codex reported connection timeouts, the Antigravity session stalled while loading, and the script did not trigger the Claude stop check. The script was corrected and stop and resume were repeated once. Approval checks come from the first run.

## Limits

The tools ran together on 2026-12-22 on one laptop, so these timings are not performance measurements. Quota notifications appeared for Codex and Claude, but quota exhaustion, account handoff, new instructions during a turn and subagents were not tested. Claude ran without the user's personal settings so that approval could be observed.

## Running the trial

The connection code is in `trial_wire.py` because trial 04 uses it as well.

Each command uses the signed-in account and spends a small amount of quota. Sessions remain in the tool's history and their IDs are printed.

```bash
python3 -B experiments/03-provider-sessions/trial.py codex
python3 -B experiments/03-provider-sessions/trial.py claude stream stop resume
```
