# Trial 04: continuity

## Question

Long tasks should continue when the interface crashes or another agent takes over. This trial checks whether a small core process can keep a job alive, let an incoming agent verify it and finish the task without starting the job again.

## Result

The design works in this trial. A job owned by the core survived a client crash, a forced core termination and two kinds of agent handoff. It ran once in every case.

| Check | Result |
|---|---|
| Client killed during a turn | Every later event was recovered in order |
| Core killed during a job | The job continued and the restarted core found it |
| Codex account 1 to Codex account 2 | Passed twice |
| Codex to Claude Code | Verification passed twice, completion passed after a waiting tool was added |
| Latest user message | Copied exactly, including Turkish letters and symbols |
| Changes during verification | None |
| Command started by Claude Code itself | Still running two seconds after Claude Code was killed |

Verification by the incoming agent took 5 seconds with Claude Code and 17 to 19 seconds with Codex. These times include tool startup.

## Findings

Claude Code first waited for the job with a sixty-second sleep and exceeded the trial's time limit. The core now offers a tool that returns when the job ends. Claude Code used it in the second run. Codex completed the task with status checks and did not call it.

A killed agent can leave its own command running without an owner. The core therefore needs to track commands started by agents as well as its own jobs. This trial shows the problem but does not test a cleanup method.

A process ID alone cannot identify a job after a core restart because the system can reuse it. The core also stores the process start time. If a process has disappeared without an exit code, the job is reported as lost and must not be assumed complete.

## Limits

An interruption stood in for an exhausted quota. The message and behavior at a real limit must be captured when one occurs. The client crash check used generated events in place of a live agent response. Core termination was tested without a connected agent. A computer restart ends jobs and was not tested. The handoff with Antigravity was not tested.

## Running the trial

The first command uses no AI tool. The others spend a small amount of quota and leave sessions in the tools' histories.

```bash
python3 -B experiments/04-continuity/trial.py local
python3 -B experiments/04-continuity/trial.py codex
python3 -B experiments/04-continuity/trial.py claude
python3 -B experiments/04-continuity/trial.py native
```
