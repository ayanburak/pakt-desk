# Data model and storage

Status — **Draft**

## Decisions

| ID | Topic | Decision | Rationale | Basis |
|---|---|---|---|---|
| 1 | User files | Treat project files as the authority and never require a proprietary copy. | Users can leave the application without converting their work. | Delegated |
| 2 | Databases | Use one application database and one database per project. | Project data can be moved or deleted independently. | Delegated |
| 3 | Search index | Store the index separately as rebuildable data. | Clearing it cannot remove original records. | Delegated |
| 4 | Large content | Store large application-owned content as files and keep references in the database. | Playground versions and long output should not enlarge every query. | Delegated |
| 5 | Settings | Store settings in documented, human-readable files. | Users can inspect and recover preferences without the application. | Delegated |
| 6 | Identity | Use permanent UUIDs independent of names and paths. | Renaming or moving an item should preserve its links. | Delegated |
| 7 | Time | Store timestamps in UTC and show local time. | Daylight saving changes must not reorder history. | Delegated |
| 8 | Migration | Back up before migrating and refuse to write data created by a newer format. | An older version could otherwise damage newer data. | Delegated |
| 9 | Integrity | Use transactions for related changes and check a database that closed unexpectedly. | Partial records can break session recovery. | Delegated |
| 10 | Export | Export records as documented JSON alongside original files. | Other tools can read exported data. | Delegated |
| 11 | Conversation steps | Store messages, commands, approvals and their outcomes, and read answers and command output from the provider history. | This applies [chat decision 21](../product/sohbet.md) without a second copy of the conversation. | Delegated |

Codex keeps no output for an interrupted command, so that output is gone after a core restart.

## Ownership

| Data | Owner | Authority |
|---|---|---|
| Documents and code | Files | Project folder |
| Decision wording | Decisions | Markdown document |
| Approval records | Decisions | Project database |
| Conversations | Sessions | Provider history, with links and metadata in the project database |
| Project registration and accounts | Workspace, Providers | Application database |
| Tasks and timeline events | Tasks, History | Project database |
| Playground items | Playground | Application data files |
| Preferences | Settings | Settings files |
| Credentials managed by the application | Providers | Operating system credential store |

## Linux locations

`<app>` stands for the eventual application identifier. Respect the corresponding XDG environment variables.

| Content | Default location |
|---|---|
| Settings | `~/.config/<app>/` |
| Databases and user content | `~/.local/share/<app>/` |
| Logs and recovery state | `~/.local/state/<app>/` |
| Search index and caches | `~/.cache/<app>/` |
| Local socket | `$XDG_RUNTIME_DIR/<app>/` |
