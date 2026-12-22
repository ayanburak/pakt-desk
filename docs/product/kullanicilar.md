# Users and workflows

Status — **Approved**

## Principles

These workflows apply the [product principles](vizyon.md) to individual work with documents, projects and agents. The [release scope](kapsam.md) determines which workflows ship at each stage.

## Decisions

| ID | Topic | Decision | Rationale |
|---|---|---|---|
| 1 | Audience | Use the profile priorities below. | Frequent AI users and developers depend on the core workflows every day. |
| 2 | Experience | Make basic tasks accessible without terminal or Git knowledge. | Advanced settings can expose technical details when needed. |
| 3 | Scenarios | Use the scenarios below for design and end-to-end testing. | They define observable tasks that users need to complete. |
| 4 | First launch | Offer a skippable start screen. | Users can explore the workspace before configuring tools. |
| 5 | Entry points | Support the terminal, desktop icon, file manager and optional file associations. | Users can start work from the tool they already have open. |
| 6 | Concurrent work | Support project tabs and independent windows with separate sessions and context per project. | Users can work across displays without mixing project conversations. |
| 7 | Exit | Quit completely when idle and offer a choice when work is active. | This avoids idle resource use and accidental interruption of agent tasks. |
| 8 | Resume | Restore the workspace state described below and let users choose whether AI sessions start automatically. | Users can resume work without rebuilding their layout or giving up control over agent execution. |

## Profiles

| Priority | Users | Main needs |
|---|---|---|
| Primary | Frequent AI users | Accounts, agents and context management |
| Primary | Software developers | Code, documents, Git and project management |
| Secondary | Researchers | Documents, sources and independent questions |
| Secondary | Nontechnical users | Documents and AI assistance |
| Secondary | System administrators | Configuration, installation and auditing |
| Future | Enterprise teams | Collaboration and centralized management |

## User scenarios

| ID | Task |
|---|---|
| S01 | Launch the application from a terminal and select a project. |
| S02 | Review documents without starting an AI session. |
| S03 | Resume an existing project where work stopped. |
| S04 | Start a new project. |
| S05 | Choose an AI account and start a session. |
| S06 | Ask a question without adding it or the answer to the lead agent's context. |
| S07 | Work on a document with an AI agent. |
| S08 | Review and approve a decision proposed by an agent. |
| S09 | Trace a past decision to its source. |
| S10 | Inspect changes made by an agent. |
| S11 | Review results in the Playground. |
| S12 | Delegate work to an auxiliary session. |
| S13 | Monitor subagent activity. |
| S14 | Switch accounts and hand over working context. |
| S15 | Inspect and manage local Git history. |
| S16 | Manage project work through GitHub. |
| S17 | Inspect and edit code files. |
| S18 | Inspect the instructions sent to an agent. |
| S19 | Manage hooks, skills, MCP servers and permissions. |
| S20 | Discover existing AI tool installations. |
| S21 | Install an AI tool from scratch. |
| S22 | Inspect and clean up the application's own data. |
| S23 | Search across a project. |
| S24 | Customize the workspace. |
| S25 | Continue local work offline. |

## First launch and exit

The start screen offers four paths. Users can discover an existing setup, create a new setup, open a project or continue without configuration. Opening a folder from the file manager and opening a Markdown file through an optional association are examples of direct entry.

When a user tries to quit during an active task, the application asks how to proceed before interrupting it.

## Saved state and preferences

Restore open documents, cursor positions, panel layout, the last project, selected accounts and available session histories. Restoring history and starting an agent are separate actions. File associations and automatic session startup are user preferences.
