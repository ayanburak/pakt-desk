# Search, history and project timeline

Status — **Approved**

## Principles

Apply [order, control and efficiency](vizyon.md) to finding earlier work and returning to a project. Search and the timeline point to existing records. Each record keeps its own authoritative source.

## Decisions

| ID | Topic | Decision | Rationale | Basis |
|---|---|---|---|---|
| 1 | Coverage | Search every content category listed below from one place. | Users may not remember which category holds the information. | Delegated |
| 2 | Scope | Search the open project by default and offer selected or all projects on request. | Daily results stay focused while earlier projects remain reachable. | Delegated |
| 3 | Methods | Support the matching options and filters below, with advanced controls shown on demand. | Simple searches should stay simple. | Delegated |
| 4 | Semantic search | Build on text search and consider optional local semantic search after measuring its cost. | A local model may conflict with the memory and disk goals. | Delegated |
| 5 | Results | Group results by category with previews and open the exact source location. | A conversation match is useful only when it leads to the relevant message. | Delegated |
| 6 | Command palette | Use one entry field for search and application commands, with `>` selecting commands. | One shortcut reduces the need for visible buttons. | Delegated |
| 7 | Indexing | Index changes incrementally while a project is open and keep the existing index after it closes. | Closed projects must not run background work. | Delegated |
| 8 | Index content | Store only what lookup needs and remove entries when their source is deleted. | An index should not become a hidden archive of deleted conversations. | Delegated |
| 9 | Exclusions | Exclude the content below by default and let users add exclusions. | Secrets should not be copied and generated files waste resources. | Delegated |
| 10 | Timeline events | Cover the event categories below and let users disable each category. | Users can reconstruct work beyond Git commits. | Delegated |
| 11 | Timeline source | Reference existing records and store only events that have no other source. | A second copy of Git or file history could disagree with the original. | Delegated |
| 12 | Grouping | Group related operations and expand their details on demand. | Hundreds of file reads should not hide one important change. | Delegated |
| 13 | Changes while away | Summarize changes since the last review point. | Opening a project does not mean the changes were reviewed. | Delegated |
| 14 | Review status | Require an explicit individual or batch action to mark changes reviewed and share that status with Git and the explorer. | One status prevents views from disagreeing. | Delegated |
| 15 | Return summary | Build a summary from local records and offer an independent AI assessment on request. | Returning to a project should not consume quota or lead context. | Delegated |
| 16 | Retention | Set retention per category, following the defaults below. | Decisions and terminal output have different long-term value. | Delegated |
| 17 | Agent access | Let agents search within their permissions across conversations from every provider, returning short results before requested details. | Agents can find earlier solutions regardless of which tool produced them. | Owner |
| 18 | Provider boundaries | Removed. | See the [decision change log](../production/karar-kaydi.md). | Owner |
| 19 | User control | Provide the index and history controls below. | Users should be able to manage data created by the application. | Delegated |
| 20 | Past project state | Defer opening a read-only view of the whole project at an earlier date. | File history and Git cover most needs at a lower cost. | Owner |

## Search

Search files, documents, conversations, decisions, tasks, Git, GitHub, Playground items, configurations, agent sessions and timeline events. GitHub results come from cached data when offline.

Matching supports full text, exact phrases, case sensitivity, regular expressions and typo tolerance. Filters cover category, file type, date, agent, account and tag.

Exclude credentials, API keys, private key files, sensitive environment variables, session tokens, dependency directories, build output, caches, large binary files and temporary conversations. Users can scan an excluded project folder directly for a single search without indexing it. Secret detection can miss values, so the interface must not promise complete detection.

For closed projects, show when the index was last updated. Refreshing it requires opening the project and follows the [trust and closure rules](calisma-alanlari.md).

## Timeline and review

Events cover project opening and closing, sessions, file and document changes, decisions and approvals, tasks, agent activity, Git, GitHub, Playground items, configuration changes, errors and recovery.

[Activity tracking](calisma-alanlari.md) can be turned off entirely. The timeline then shows only what Git, file history and other existing sources provide. Mark gaps and unknown origins explicitly, including changes made while the application was closed.

The change summary counts created, modified and deleted files, decisions, tasks and commits, and shows how many changes remain unreviewed. Follow the [Git review rules](git.md) for comparison points.

The return summary shows the last work date, last task, completed and unfinished work, pending decisions and the next planned task.

## Retention and control

Keep decision history until the user deletes it. Limit detailed terminal output and activity events by default. [File history](dosya-yonetimi.md) and [Playground versions](playground.md) follow their own limits.

Users can inspect index size and indexed folders, change indexing rules, rebuild or clear the index, export history, clear selected categories and stop recording. The [storage view](ayarlar.md) shows the disk use.
