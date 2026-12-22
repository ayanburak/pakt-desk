# Context management and independent questions

Status — **Approved**

## Principles

Apply [control and efficiency](vizyon.md) to what reaches each agent. Keep the lead's working context separate from side conversations. See [session controls](sohbet.md) for handoff and recovery and [agent delegation](ajanlar.md) for subagent inputs and results.

## Decisions

| ID | Topic | Decision | Rationale |
|---|---|---|---|
| 1 | Inspector | Break down each session's context into expandable categories with inspectable content where available. | Users can trace the causes of context growth. |
| 2 | Evidence | Label values as verified, calculated, estimated or unknown. | Users need to distinguish observations from approximations. |
| 3 | Indicator | Show a persistent, hideable context indicator that opens the inspector. | Users can monitor capacity while working. |
| 4 | Outgoing messages | Show estimated additional context while composing and expand the breakdown on demand. | Users can review large inputs without an extra confirmation for every message. |
| 5 | Alerts | Let users adjust context occupancy thresholds. | Different tasks need different warning levels. |
| 6 | Budgets | Offer optional, configurable task budgets and indicate which limits can be enforced. | A warning alone cannot guarantee a spending cap. |
| 7 | Entry points | Allow independent questions from all project surfaces listed below. | Users can ask about an item where they encounter it. |
| 8 | Presentation | Start in a small nearby window that expands into a panel or tab. | Brief questions can grow into longer discussions. |
| 9 | Initial input | Include only the question and explicitly selected material by default. | Narrow inputs avoid unnecessary disclosure and context use. |
| 10 | Access | Start with supplied material only and allow requests for additional access. | A small question should not trigger unrestricted project reads. |
| 11 | Account and model | Allow selection for each question with optional recall. | Users can switch subscriptions freely. |
| 12 | Follow-up | Continue in the same independent thread. | Follow-up questions can use earlier answers without expanding the lead context. |
| 13 | Transfer | Preview the full thread, an editable summary, selected messages or only the result before explicit transfer to the lead. | Users decide exactly what enters the lead conversation. |
| 14 | History | Keep source-linked question history separate and offer temporary questions. | Short exchanges should not clutter the main session list. |
| 15 | Context packages | Let users create reusable groups of sources for specific tasks. | Users can reuse a selection without picking each file again. |
| 16 | Repetition | Detect previously shared content and offer a choice before sending it again. | A prior send does not prove that the content is still active. |
| 17 | Large outputs | Keep full output locally and send relevant excerpts or a summary, with further retrieval on demand. | Long logs can crowd out useful context. |
| 18 | Compaction | Provide the supported compaction controls below. | Summarization can omit important details. |
| 19 | Pinned information | Prioritize pinned material during recovery, handoff and context refresh. | Important information can be restored without resending it on every turn. |
| 20 | Analysis | Analyze usage by session, task, account, project and time range. | Users can identify recurring sources of waste. |
| 21 | Optimization | Present local findings and require approval before applying changes. | Users retain control over what the agent receives. |

## Measurements and controls

Group instructions, hook output, skill content, tool definitions, conversation history, file contents and command output. Show the estimated contribution of the message, selection and attachments before sending. Distinguish provider-reported values from calculations over known inputs, estimates and missing data. Follow the [session evidence rules](yonergeler.md) when identifying what reached the model.

Measure context occupancy separately from cumulative tokens, API cost and elapsed time. Each can have its own budget. Proposed starting alerts are a quiet indication at 50%, a visible warning at 75%, a critical warning at 90% and management options at 95%. These are adjustable starting points.

## Independent questions

Start from a chat message, selection, document, section, code snippet, file, folder, terminal output, error, Git change, past decision, Playground item, AI configuration or blank prompt.

Identify mandatory provider instructions separately. For extra access, show the requested resource and estimated context cost where available. Let the user allow access, select a smaller passage or deny the request. Do not automatically forward independent conversations to the lead.

## Preservation and review

For previously shared material, show the last transfer and available changes. Offer changes only, full content or cancellation. Flag uncertainty about what remains in active context.

When supported, notify users of compaction, preserve working state beforehand, retain key decisions separately, show compaction history and accessible summaries, allow manual compaction and restore missing context afterward. Pinning cannot guarantee continued presence in a provider's context. Apply [provider decision 12](saglayicilar.md#long-tasks-and-quota-exhaustion) during a live handoff.

Use measured or reliably estimated data to break down usage and identify major contributors. Look locally for duplicate instructions, excessive hook output, repeated file reads, costly MCP definitions, recurring large terminal output and unused configuration loaded repeatedly. Label projected savings as estimates.
