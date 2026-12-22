# Lead agents, auxiliary sessions and subagents

Status — **Approved**

## Principles

Apply [control and efficiency](vizyon.md) to delegation. See [chat and sessions](sohbet.md) for session types, provider transfers and task continuity, and [provider capabilities](saglayicilar.md) for integration limits.

## Decisions

| ID | Topic | Decision | Rationale |
|---|---|---|---|
| 1 | Leadership | Allow at most one active lead per project at a time. | Users can identify who coordinates the work and change the lead when needed. |
| 2 | Identity | Treat leadership as a transferable role independent of the account. | Switching subscriptions can preserve the organization of the project. |
| 3 | Subagents | Support both provider-native and application-managed subagents. | Users can combine native delegation with work across tools and accounts. |
| 4 | Monitoring | Provide a list and interactive agent tree using available observations. | Users can inspect both overall progress and individual assignments. |
| 5 | Delegation | Allow agents to create subagents within user-defined limits. | Routine delegation can proceed under user control. |
| 6 | Limits | Make all delegation limits below configurable. | Users can bound cost, resource use and access. |
| 7 | Assignment | Combine structured task descriptions with free-form instructions. | Agents need a clear objective and room for task-specific guidance. |
| 8 | Context | Share selected task context and let subagents request additional information. | Each worker can start with just the information needed. |
| 9 | Results | Send the lead a summary and keep detailed results available on demand. | Large reports should not automatically consume the lead's context. |
| 10 | Communication | Permit direct communication among sessions and agents within user permissions and expose message history. | Users can trace exchanges without manually relaying each message. |
| 11 | Handoff | Let users select the task, context, files, results and working state to transfer. | Handoffs can preserve progress while limiting disclosure. |
| 12 | Concurrent edits | Detect conflicts, assign file responsibility by task and use controlled locking where necessary. | Concurrent agents can otherwise overwrite one another's work. |
| 13 | Workspace | Choose a shared workspace or isolated Git worktree per task. | Independent code changes may require isolation while document review can share files. |
| 14 | Intervention | Offer supported controls below and show their effects. | Users need to intervene without guessing what a control will change. |
| 15 | Failure | Use task importance and policy to select bounded retry, reassignment or notification. | A noncritical failure need not halt the entire project. |
| 16 | Templates | Let users define reusable agent templates. | Recurring tasks can reuse instructions and permissions. |
| 17 | Agent meetings | Revisit multi-agent deliberation during roadmap planning for a future release beyond v1.0. | Independent proposals and peer critique could improve decisions but add cost and complexity. |

## Delegation and configuration

The lead and auxiliary sessions can delegate within policy. A provider-native subagent runs under the provider's facilities. The application can start a managed subagent through another account or tool. Native observations and controls depend on provider support.

Configurable limits cover concurrency, total agents per task, nesting depth, providers, accounts, models, duration, token budget, API cost, file access and permitted tools.

Task descriptions support an assignment, objective, inputs, expected output, permissions, context, delivery instructions and free text. Templates can specify instructions, tools, permissions and optional provider preferences.

## Monitoring and intervention

Show the provider, account, model, parent, assignment, status, elapsed time, context use, token consumption, accessed files, commands, active processes, latest message and results where available. Show which agent is working on each file. External editors may bypass application locks.

Offer pause, resume, stop, new instructions, cancellation, reassignment, permission changes, context inspection, workspace inspection, result review and messaging the parent. Apply the [handoff authorization rule](sohbet.md) when transferring a task to another provider.
