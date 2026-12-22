# Main flows and lifecycle

Status — **Approved**

## Decisions

| ID | Topic | Decision | Rationale | Basis |
|---|---|---|---|---|
| 1 | Startup | Show the window before loading histories, indexes or provider status. | Local work should not wait for optional information. | Delegated |
| 2 | Agent startup | Start an agent only after project trust and an explicit user action or saved startup preference. | Opening a project should not consume quota unexpectedly. | Delegated |
| 3 | Message delivery | Save an outgoing message before sending it and track whether the provider acknowledged it. | A crash must not lose or duplicate the user's words. | Delegated |
| 4 | Single controller | Give one agent at a time a lease to control a task. | Two agents must not repeat the same commands. | Delegated |
| 5 | Uncertain outcome | Never automatically repeat a command whose outcome is unknown. | Repetition can cause duplicate changes. | Delegated |
| 6 | Shutdown | Stop accepting work, save checkpoints, close processes in order and report survivors. | Exit should leave no hidden process. | Delegated |
| 7 | Job identity | Identify a process by its ID and start time, and report it as lost when it disappears without an exit code. | Systems reuse process IDs and an absent process may not have succeeded. | Delegated |
| 8 | Lost acknowledgement | Send each message with its own ID and look for that ID in the provider history after a crash. | The history shows whether the message arrived without sending it again. | Delegated |
| 9 | Idle agent | End an idle agent when no client is connected and resume it with the next message. | An unused agent should not hold memory. | Delegated |

## Startup

| Step | Action | On failure |
|---|---|---|
| 1 | Connect to the core or start it | Offer retry and diagnostics |
| 2 | Read settings | Use safe defaults and preserve the damaged file |
| 3 | Check the storage version | Apply the [migration rules](veri.md) |
| 4 | Show the window and previous layout | Show the default layout |
| 5 | Request project trust | Keep the project in restricted mode |
| 6 | Load history, index and provider status gradually | Disable only the affected feature |

## Lead message

1. Save the message and selected context references.
2. Check permissions and the context budget.
3. Send the message through the provider adapter.
4. Record acknowledgement and stream events in order.
5. Route approval requests to the user or the applicable policy.
6. Record results, file changes and usage.
7. Save a checkpoint when the turn ends.

## Handoff

1. Stop the current agent from starting new work.
2. Save the checkpoint and list processes owned by the core.
3. Start the incoming agent without permission to change files.
4. Ask it to verify the actual files, processes and pending work.
5. Transfer the task lease after verification.
6. End the previous agent only after the transfer succeeds.

If verification fails, keep existing processes and return control to the user. Processes started inside a provider CLI may outlive it without an owner. Track them, and never describe them as transferable without evidence. [Trial 04](../../experiments/04-continuity/README.md) completed this sequence between two Codex accounts and from Codex to Claude Code.

## Session states

| State | Possible next states |
|---|---|
| Starting | Ready, failed |
| Ready | Working, ended |
| Working | Ready, awaiting approval, awaiting quota, handing off, interrupted, failed |
| Awaiting approval | Working, interrupted, failed |
| Awaiting quota | Working, handing off, ended |
| Handing off | Working, interrupted |
| Interrupted | Working, ended |
| Failed | Starting, ended |

## Closing and recovery

Closing the last window follows the user's [active task choice](../product/kullanicilar.md). After a crash, compare the last checkpoint with actual files and processes. Show uncertain actions and wait for a decision before repeating them.
