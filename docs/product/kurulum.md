# AI tool installation and configuration

Status — **Approved**

## Principles

Apply [order and control](vizyon.md) throughout the life of an installation. See [providers and accounts](saglayicilar.md) for authentication, account isolation and the distinction between unlinking an account and deleting its data.

## Decisions

| ID | Topic | Decision | Rationale |
|---|---|---|---|
| 1 | Lifecycle | Support discovery, installation, configuration, updates, repair, relocation and removal. | Users can manage a tool throughout its lifetime. |
| 2 | Methods | Let users select from officially supported installation methods. | Users can choose a method that fits their environment. |
| 3 | Locations | Let users choose locations wherever the provider supports it. | Existing directory layouts can stay intact. |
| 4 | Plan | Present the installation plan below and obtain approval before execution. | Users can review system changes in advance. |
| 5 | Inventory | Record all detectable components and changes and flag uncertain ownership. | Removal needs reliable evidence about which files belong to a tool. |
| 6 | Adoption | Enroll existing installations without changing their configuration. | Users can inspect a working setup before deciding whether to change it. |
| 7 | Versions | Support updates, version pinning and rollback where previous versions are available and supported. | Users can recover from an incompatible release. |
| 8 | Updates | Notify users when updates are available and apply them only after user approval. | Users control when a working installation changes. |
| 9 | Editing | Provide visual and source editors that preserve unrecognized settings. | New and custom fields survive visual edits. |
| 10 | Protection | Use the configuration safeguards below. | Invalid or interrupted writes should leave a recoverable configuration. |
| 11 | Sharing | Support creating, linking and detaching shared sources and inspecting their impact. | One source can serve multiple accounts without hidden side effects. |
| 12 | Portability | Export and restore a portable configuration package with selectable contents. | Users can recreate a setup on another machine. |
| 13 | Repair | Diagnose issues, propose a repair plan and apply it only with approval. | Repairs should respect manual settings. |
| 14 | Removal | Offer a categorized removal plan with selectable items and verification. | Users can preserve personal and shared resources. |
| 15 | Verification | Check recorded paths after removal and report remaining files and why they remain. | Users can distinguish preserved data from unexpected leftovers. |
| 16 | Privileges | Use operating system elevation only for the operation that needs it. | The rest of the application retains normal user privileges. |
| 17 | Reinstallation | Offer the optional full reinstallation workflow below. | Users can rebuild a setup after reviewing the impact and verifying a backup. |

## Installation plan and inventory

Show the tool and version, download source, commands, dependencies, new directories, files to change, environment variables, required privileges, estimated disk usage and rollback method.

Track executable paths, configuration files, session data, caches, logs, symbolic links, dependencies, environment variables and shared resources. Identify uncertain entries explicitly. Show affected accounts before editing a shared source.

## Configuration safeguards

Back up the original before changes. Compare the original and proposed contents, check syntax and validate known setting values. Save atomically, retain change history and allow restoration of earlier configurations.

## Portable package defaults

| Included | Excluded |
|---|---|
| Tool and version information, account definitions, instructions, skills, hooks, MCP settings and permission preferences | Credentials, API keys and session histories |

Apply these exclusions to values embedded in selected files as well.

## Removal and verification

List program files, caches, logs, configurations, conversation histories, personal instructions and shared files separately. Show affected accounts and tools, exact paths and estimated space reclaimed. Verify the result against the inventory after removal.

## Full reinstallation

1. Inspect the current setup.
2. Inventory its components.
3. Create and verify a backup.
4. Present the proposed setup.
5. Identify components selected for removal.
6. Obtain user approval.
7. Remove the selected components.
8. Install the new setup.
9. Verify that the tools work.
10. Report the outcome.
