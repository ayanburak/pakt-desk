# Workspaces and project management

Status — **Approved**

## Principles

The [product principles](vizyon.md) guide how users organize folders, control access and keep inactive projects from consuming resources. See [users and workflows](kullanicilar.md) for tabs, windows and session restoration.

## Decisions

| ID | Topic | Decision | Rationale |
|---|---|---|---|
| 1 | Roots | Give each project one main folder and optional additional folders. | Related files can stay in their original locations. |
| 2 | Eligibility | Accept any local folder. | Document collections can stand alone without Git. |
| 3 | Creation | Open existing folders, create empty folders, optionally initialize Git or clone a remote repository. | Users can start projects from the workspace. |
| 4 | Detection | Detect relevant features automatically and let the user adjust them. | Projects show tools relevant to their contents. |
| 5 | Storage | Store project settings in local application data by default and allow explicit creation of a portable configuration. | Users can transfer selected settings without adding files to every folder they open. |
| 6 | Identity | Assign a stable project ID independent of its path and allow relinking. | Moving a folder should preserve conversations, history and layout. |
| 7 | Organization | Support the organization controls listed below. | Users can group projects without moving folders. |
| 8 | Opening view | Default to the overview on first open and the previous layout on return, with a user override. | New users get their bearings and returning users can resume work. |
| 9 | Settings | Inherit global settings and allow project overrides. | Common preferences can be reused across projects. |
| 10 | Trust | Ask for trust confirmation every time a project opens, including previously trusted projects. | Users decide whether to trust the project for the current opening. |
| 11 | Terminal | Support the launch commands below. | Users can enter a workspace directly from their shell. |
| 12 | Removal | Remove a listing without touching project files and offer separate deletion of application-owned project data. | Removing a shortcut should preserve user work. |
| 13 | Activity | Enable local project activity tracking by default, disclose it when a project first opens and let users turn it off. | The change summary needs these records and users still control tracking. |
| 14 | Closure | Stop all project background work, including file watching and indexing, when the project closes. | Closed projects should not consume ongoing resources. |

## Opening and closing

Feature detection can recognize Git repositories, GitHub remotes, Markdown, Python, Node.js and AI configuration files. Detection itself never executes project commands or installs tools. Adding a folder does not grant agents access to it.

Restoring a project also opens it. Apply the trust prompt before running project hooks or automatically resuming agent work. Restoring a layout does not grant trust. Switching between already open tabs does not reopen a project.

## Project list and overview

Users can set a display name, short description, icon, optional color and tags. They can group, pin, favorite and archive projects and see when each was last opened.

The overview stays one click away. It shows recent documents and conversations, active tasks, decisions awaiting review, unreviewed changes, Git status, the lead agent and account, and project shortcuts.

## Terminal entry points

`app` stands for the eventual executable name.

| Command | Action |
|---|---|
| `app` | Start normally. |
| `app .` | Open the current directory. |
| `app ~/dev/caravan` | Open the specified directory. |
| `app --project caravan` | Open a registered project by name. |
| `app --new-window` | Open a separate window. |
| `app --no-ai` | Open without starting AI sessions. |
| `app --safe-mode` | Start with restricted permissions. |
| `app --help` | Show command help. |

## Data and configuration

The workspace manages project IDs, folder links, organization and layout. Accounts are available across the application. Project overrides cover the lead agent, default assistant, model, context rules, permissions, MCP servers, skills, panel layout, file filters and Git preferences.

Optional local activity tracking covers project creation date, active working time, last work date, session count, agents used and change history.
