# GitHub integration and local tasks

Status — **Approved**

## Principles

Apply [control and independence](vizyon.md) to local tasks and remote collaboration. [Local Git management](git.md) covers hosting-independent operations. These decisions describe product capabilities. See [release scope](kapsam.md) for delivery targets.

## Decisions

| ID | Topic | Decision | Rationale |
|---|---|---|---|
| 1 | Scope | Support everyday GitHub project work inside the application. | Users can follow development without repeatedly switching to a browser. |
| 2 | Accounts | Support multiple GitHub accounts and account selection per project. | Users can separate personal and organizational work. |
| 3 | Connection | Support existing GitHub CLI authentication and an application-managed authorization flow. | Users can connect with or without the CLI. |
| 4 | Navigation | Provide all sections below and let users hide unused sections. | Users can focus on relevant tools. |
| 5 | Issues | Support the full issue workflow below. | Issues can follow work from planning through review. |
| 6 | Boards | Support configurable views and GitHub Projects synchronization where available. | Users can plan and track work in the same workspace. |
| 7 | Local tasks | Provide local tasks and boards without requiring GitHub. | Document-only projects also need task tracking. |
| 8 | Assignment | Let users send a task to the lead, assign an auxiliary session, start an agent or request an independent review. | Users can delegate from the task itself. |
| 9 | Traceability | Link a task to the work and evidence listed below. | Users can reconstruct how a task was completed. |
| 10 | Pull requests | Support creation, review, optional AI help and merging. | Users can inspect and act on changes in context. |
| 11 | Actions | Support workflow monitoring, controls, artifacts and independent error analysis. | Users can investigate failures without filling the lead context with logs. |
| 12 | Milestones and releases | Manage milestones and prepare releases. Require explicit user approval before publishing. | Users control when a release becomes public. |
| 13 | Identities | Support GitHub App bots and identity selection per operation type. | Users can separate personal actions from automation. |
| 14 | Agent permissions | Provide configurable permissions with the defaults below. | Remote actions have different consequences from reading project data. |
| 15 | Offline work | Show cached data and allow local drafts offline. Require approval to synchronize drafts after reconnection. | Reconnecting must never send drafts automatically. |
| 16 | Notifications | Let users configure notifications per project and event. | Users control interruptions across projects. |

## Views and workflows

Provide an overview, issues, project board, milestones, pull requests, Actions, releases, discussions, contributors, notifications and repository settings.

- Create, edit, close and reopen issues. Support comments, labels, assignees, milestones, subtasks, dependencies, search, filtering, bulk operations, templates and conversation links.
- Support drag and drop, custom columns and fields, filtering, sorting, tables, Kanban and timeline views. Keep local boards usable independently of GitHub Projects.
- Link tasks to agent sessions, subagents, documents, decisions, Git branches, commits, pull requests, Playground items and test results.
- Compare pull request changes, review code, comment on lines, request reviews, approve, request changes, inspect automated checks, merge and close.
- Show workflow runs, outcomes, logs and failed steps. Support reruns, manual starts for eligible workflows, cancellation, artifact downloads and [independent questions](baglam.md) about failures.
- Create and edit milestones and inspect progress and related tasks. Prepare release notes, attach files, manage drafts and prereleases and inspect published releases.

## Agent permission defaults

| Default | Operations |
|---|---|
| Allowed | Read repository information, issues and boards |
| Approval required | Create or close issues, post comments, change boards, open or merge pull requests and publish releases |
| Blocked | Delete repositories or change visibility |

## Notification preferences

Offer separate controls for new issues, comments, pull requests, review requests, failed tests, releases, task assignments and completion of linked agent tasks.
