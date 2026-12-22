# Chat and sessions

Status — **Approved**

## Principles

Apply the [product principles](vizyon.md) to readable conversations, deliberate context sharing and recoverable work. The [provider capability view](saglayicilar.md) identifies which controls each tool supports.

## Decisions

| ID | Topic | Decision | Rationale |
|---|---|---|
| 1 | Interface | Provide a shared chat interface with access to the original terminal. | Users can reach tool-specific features while keeping a familiar chat workflow. |
| 2 | Message layout | Use the bubble layout defined in [interface decision 6](../ux/arayuz.md). | The project owner selected it in the interface trial. |
| 3 | Composer | Support the composition and preview tools below. | Users can inspect their outgoing context. |
| 4 | References | Support project resources through inline references with a choice of content to share. | Users can limit each message to relevant material. |
| 5 | Responses | Make references and actions interactive as described below. | Users can move directly from a response to the relevant work. |
| 6 | Activity | Summarize progress and expand details, terminal output and changes on demand. | Long outputs should remain accessible without overwhelming the conversation. |
| 7 | Questions | Support structured questions and preview the final reply before sending. | Users can verify how the application represents their choices. |
| 8 | During execution | Offer queueing, immediate delivery and interruption with new instructions where supported. | Users can correct a running task or defer a follow-up. |
| 9 | Organization | Manage sessions with the metadata and controls below. | Users can locate earlier work across accounts. |
| 10 | Types | Support lead, auxiliary, independent question, document, research and temporary sessions. | Different tasks need different context and retention behavior. |
| 11 | Branching | Start an independent branch at a chosen message with selected context. | Users can explore alternatives without extending the main thread. |
| 12 | Editing sent messages | Create a branch and retain the original history without reverting file operations. | Earlier decisions need a traceable source. |
| 13 | Task controls | Provide the supported task controls listed below. | Users need oversight of long-running jobs. |
| 14 | Quota policy | Allow per-task selection and reusable continuity profiles. | Recurring workflows can reuse a strategy without a mandatory default account. |
| 15 | Handoff | Support transfers within a provider and technically supported transfers across providers with explicit prior authorization. | Users control which providers receive their work. |
| 16 | Process ownership | Use a central process manager for task processes launched by the application. | Jobs can remain available during an agent change. |
| 17 | Recovery | Save checkpoints at significant steps and on interruption. | A sudden interruption may prevent a final save. |
| 18 | Failed verification | Preserve existing processes, wait safely and notify the user if handoff cannot be verified. | Restarting blindly risks lost or duplicate work. |
| 19 | Closing | Offer to stop tasks, keep the application open or continue supported tasks in the background. | The user decides how active work ends. |
| 20 | Notifications | Allow desktop notification preferences per event. | Users can choose which events warrant interruption. |
| 21 | History | Link provider histories, store application metadata locally and offer independent archives on demand. | Users can preserve conversations without routinely duplicating them. |
| 22 | Export | Export conversations as Markdown, JSON and HTML. | These formats serve reading, data transfer and presentation. |

## Conversation controls

The composer supports multiline Markdown, draft recovery, sent message history, drag-and-drop files, pasted images, selected document passages, code snippets, estimated tokens, attachment previews and keyboard shortcuts.

Use `@` to reference files, folders, document sections, decisions, tasks, sessions, Playground items and Git content. Choose the full content, an excerpt or just a reference before sending.

Open files, lines, document sections, decision sources, tasks, commits, Playground items and web links from responses. Code blocks offer copying, comparison and application to a file. Commands offer inspection, copying and execution after approval.

Questions support single and multiple selections, text, numbers, file and folder pickers, rankings, comparisons, approval or rejection and grouped replies.

## Session records

Support editable names, suggested titles, descriptions, tags, favorites, pinning, archiving, project and task links, creation and last-use dates, account and model history, context and usage information. Temporary sessions keep no persistent application conversation history. Explain any separate provider retention.

## Task continuity

Offer pause, resume, stop, new instructions, queued tasks, terminal and process inspection, related files, account handoff and manual state capture. Identify unsupported actions.

On quota exhaustion, users can request a prompt, stop and wait, resume automatically after reset, hand off to a preselected eligible account or use a saved profile. Follow [provider decision 12](saglayicilar.md#long-tasks-and-quota-exhaustion) for the actual transfer and resumption requirements. Verify control of processes created internally by each CLI separately.

Checkpoints cover the original task, exact last user message, active instructions, completed and pending work, changed files, executed commands, active processes, test results, Git state, interruption reason and last verified point.

A background task keeps its project active. Apply [workspace decision 14](calisma-alanlari.md) when the project closes and [exit decision 7](kullanicilar.md) when idle.

## Desktop notifications

Provide individual controls for completion, failure, approval requests, agent questions, low quota, exhausted quota, account handoff, resumption after reset, approaching the context limit and unexpected process termination.
