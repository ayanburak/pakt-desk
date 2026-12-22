# Local Git management

Status — **Approved**

## Principles

Apply [control and independence](vizyon.md) to repositories with or without a remote. Use [local file history](dosya-yonetimi.md) for changes outside commits and [agent controls](ajanlar.md) for delegated work.

## Decisions

| ID | Topic | Decision | Rationale |
|---|---|---|---|
| 1 | Scope | Provide visual controls for everyday Git work and separate access to advanced operations. | Users can manage a local repository without a terminal or GitHub account. |
| 2 | Navigation | Offer the sections below and allow advanced sections to be hidden. | Users can focus on the tools they use. |
| 3 | History | Provide a visual branch graph and searchable commit history. | Users can follow how branches and changes relate. |
| 4 | Comparison | Offer the text, rendered document and image comparisons below. | Users can inspect changes in the form most useful to them. |
| 5 | Staging | Stage entire files, individual hunks or selected lines. | Users can separate unrelated work in one file. |
| 6 | Messages | Support manual commit messages, templates and optional AI suggestions based only on staged changes. | The message should describe the content of the commit. |
| 7 | Branches | Support the branch operations below and preview the impact of deletion and merging. | Users can manage branches with a clear view of consequences. |
| 8 | Conflicts | Offer a visual merge editor with optional AI assistance and user review and approval of the result. | Users retain control over conflicting edits. |
| 9 | Advanced operations | Expose the advanced Git operations listed below. | Less frequent actions remain available when needed. |
| 10 | Preview | Keep command previews accessible and require them for risky operations. | Users can see what the application will run. |
| 11 | Recovery | Require impact analysis and explicit approval for risky operations and create recovery points where possible. | Users need to understand possible loss and recovery options. |
| 12 | Worktrees | List, create, attach and remove all worktrees, including those created outside the application. | Users can account for every working directory. |
| 13 | Agent permissions | Configure Git permissions separately from file writes using the defaults below. | Editing a file should not implicitly authorize publishing it. |
| 14 | Review | Track reviewed and unreviewed changes per file across the comparison ranges below. | Users can catch up with committed and uncommitted work. |
| 15 | Attribution | Record verified change sources locally, separately from commit authorship. Never add agent attribution to commits automatically. | The person committing a change may differ from the actor who edited the file. |
| 16 | Remotes | Support remote management independently of the hosting provider. | Projects can use different Git hosts. |
| 17 | Diagnostics | Run repository health checks on request and require separate approval for fixes. | Users control resource use and repairs. |
| 18 | Unversioned folders | Disable Git operations and offer optional repository initialization. | Opening a folder should leave it untouched. |

## Views and operations

Provide overview, changes, commit history, branches, tags, stashes, worktrees, remotes, operation history and repository settings. Show worktree paths, branches, usage and change status.

Show commit messages, authors, dates, branches, tags and changed files. Support commit ID search, author, date and message filters, per-file history and comparison between commits.

Offer side-by-side and unified diffs, line and word highlighting, whitespace filtering, rendered Markdown, before-and-after images and move or rename indicators. For conflicts show current and incoming changes alongside an editable result.

Create, switch, rename, delete, compare, merge and protect branches. Allow branching from a commit and identifying merged branches. Advanced controls cover stash, cherry-pick, revert, reset, rebase, squash, amend and reflog.

Manage remote names and URLs, fetch, pull, push, inspect remote branches, compare local and remote branches, list unpushed commits and check authentication status.

## Safeguards and permissions

Preview the command, effect and recovery options. Risky operations include discarding uncommitted work, deleting unmerged branches, rewriting history, hard resets, cleaning untracked files and forced remote operations. Show recovery point locations, coverage and storage usage.

| Default for agents | Operations |
|---|---|
| Allowed | Status, history and comparison |
| Approval required | Staging, branch creation, commit, merge and push |
| Blocked | History rewrites and force pushes |

## Review and diagnostics

Compare against the last user review, last session, latest commit, a date or two selected points. Keep unreviewed changes visible until the user marks the relevant files reviewed. Use local history for uncommitted changes. Mark unknown origins explicitly.

Check broken references, missing objects, abandoned worktrees, remaining merged branches, large files, disk use, potentially sensitive tracked files, missing author information and broken remote connections.
