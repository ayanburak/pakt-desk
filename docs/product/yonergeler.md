# Instructions, skills, hooks and MCP

Status — **Approved**

## Principles

Apply [order, control and efficiency](vizyon.md) to the resources an agent can use. See [installation and configuration](kurulum.md) for shared sources and backup safeguards and [provider capabilities](saglayicilar.md) for integration limits.

## Decisions

| ID | Topic | Decision | Rationale |
|---|---|---|---|
| 1 | Instruction sources | Inspect every supported layer listed below. | Users need to trace instructions to their origin. |
| 2 | Sharing | Combine common instructions with provider-specific additions. | Users can maintain shared rules in one place. |
| 3 | Editing | Show source, reach, cost and history alongside the instruction editor. | Users need to see who relies on a rule before changing it. |
| 4 | Relationships | Offer lists, tables and an interactive dependency map. | Tables support routine management while the map reveals indirect dependencies. |
| 5 | Session preview | Show expected inputs before launch and verified observations afterward. | Users can investigate differences between expected and actual behavior. |
| 6 | Conflicts | Run technical checks locally and semantic checks in an independent AI session only on request. | Intentional overrides can look like contradictions. |
| 7 | Skills | Manage skills and their supporting files throughout their lifecycle. | A skill can depend on multiple resources. |
| 8 | Skill creation | Offer a visual form, source editing and optional AI assistance. | Users can combine guided setup with precise editing. |
| 9 | Hooks | Manage hook definitions and inspect their execution details. | Users need to understand what runs and what it produces. |
| 10 | Hook tests | Prefer isolated tests and require separate approval for execution in the real environment. | Hooks can change files or contact services. |
| 11 | MCP servers | Provide the server controls and inspection tools below where supported. | Users need to diagnose connections and inspect available tools. |
| 12 | MCP tools | Allow individual tools to be enabled or disabled where supported. | Selective activation can reduce unnecessary access and context use. |
| 13 | MCP sharing | Bind shared server definitions to accounts and projects independently. | Users can reuse a definition without enabling it everywhere. |
| 14 | Profiles | Let users create configuration profiles and preview the effects before applying a switch. | Different work requires different instructions, skills and tools. |
| 15 | Active sessions | Identify affected sessions and offer supported reloads or controlled restarts. | Users can update stale sessions without interrupting unrelated tasks. |
| 16 | Evidence | Distinguish the six evidence states below. | A configured resource alone gives no proof of model input. |
| 17 | Change history | Record impact and support rollback without exposing secrets in history. | Users can investigate changes and restore a working setup. |

## Instruction editor and map

Cover global profiles, provider, account, project, subdirectory and session instructions, dynamic hook output and imported files. Show source path, type, linked accounts, active projects, estimated token cost, loading method, versions and possible conflicts.

Trace links from a file to all dependent accounts and from an account to all sources. Distinguish physical files from symbolic links, flag broken links, preview affected accounts and open the source directly. Check for duplicate loads locally. Show precedence where known and flag possible contradictions for review.

## Session inspection

Preview the selected project and account, expected instructions and hooks, accessible skills, MCP servers and estimated starting context. Never execute hooks merely to populate a preview. Compare predictions with observations after launch.

| State | Evidence |
|---|---|
| Configured | A setting references the resource. |
| Accessible | The agent can use the resource. |
| Loaded | Loading was confirmed. |
| Sent | Delivery to the model was confirmed. |
| Failed | An operation reported a failure. |
| Unknown | Evidence is insufficient to determine the outcome. |

## Management controls

- Skills support creation, inspection, editing, activation, deactivation, account and project bindings, import, export, version history, source inspection, estimated context cost, usage history and missing file checks.
- Hooks expose name, trigger, command, arguments, configuration source, working directory, linked accounts, last result, duration, output and estimated token cost. Tests show standard output, standard error, exit code, duration and detected file operations.
- MCP controls include installation, removal, start, stop, restart, configuration, account and project bindings, tool listings and descriptions, connection status, usage history, errors, estimated context cost and permission scope. Lifecycle controls depend on the connection method.

## Configuration and history

Profiles group the instructions, skills and tools used for a workflow. After a configuration change, identify active sessions still using earlier settings. History records the previous and new values, time, actor, affected files, accounts and projects, and rollback availability. Keep secrets out of plaintext history.
