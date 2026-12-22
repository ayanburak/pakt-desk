# File management and code editing

Status — **Approved**

## Principles

Apply [order, control, efficiency and independence](vizyon.md) to browsing, editing and inspecting changes. The [workspace](calisma-alanlari.md) supplies project folders and settings. The [release scope](kapsam.md) distinguishes the initial file browser from the stable release editor.

## Decisions

| ID | Topic | Decision | Rationale |
|---|---|---|---|
| 1 | Explorer | Offer a folder tree and optional alternative views. | Source trees and document collections benefit from different layouts. |
| 2 | File operations | Support the full set of operations below. | Users can handle everyday file tasks in the workspace. |
| 3 | Deletion | Send items to the operating system trash by default and require separate confirmation for permanent deletion. | Users can recover files without maintaining a second trash store. |
| 4 | Visibility | Hide unnecessary development output by default and make every filter adjustable. | Users can reduce clutter while keeping important configuration files accessible. |
| 5 | Tabs | Support previews, persistent tabs, pinning, rearrangement, splits, reopening and unsaved indicators. | Users can compare files without losing their editing position. |
| 6 | Code editor | Provide the reading and editing tools listed below. | Basic code changes should remain lightweight. |
| 7 | Saving | Default to manual saving, with optional autosave and recovery of unsaved work. | Recovery protects drafts while users control when edits reach disk. |
| 8 | External changes | Reload clean files automatically and offer comparison and merging when local edits exist. | Neither writer should silently overwrite the other's changes. |
| 9 | History | Provide local history independent of Git, with an off switch and configurable retention limits. | Users can recover earlier versions even outside repositories. |
| 10 | Agent activity | Show observable agent activity and review status in the explorer. | Users can inspect changes and their origin. |
| 11 | Selected code | Offer the selection actions below and isolate explanations and independent questions from the lead by default. | Side questions should preserve the lead agent's context. |
| 12 | Previews | Support the file views below and defer audio and video previews. | This covers common project files without the initial cost of multimedia support. |
| 13 | Large files | Read incrementally and limit editor features when needed. | Large logs and datasets should not freeze the workspace. |
| 14 | External editors | Let users open a file in an external editor of their choice. | Users can keep their preferred tools. |
| 15 | Access | Check human and agent access separately and resolve symbolic links before checking the target. | Opening a file as a user should not grant an agent access. |

## Explorer and tabs

Users can create files and folders, rename, move, copy, cut, paste, drag and drop, duplicate, select multiple items, rename in bulk and delete. They can copy full or relative paths, reveal an item in the system file manager, open a terminal in its directory, launch an external application and inspect properties.

Filters cover hidden files, Git-ignored paths, dependency directories, caches, build output, custom patterns and AI configuration. Keep configuration such as `.claude`, `.codex` and `AGENTS.md` easy to reach. Visibility never changes permissions.

Single-click to preview and double-click to keep a tab open. Users can pin and drag tabs, split the editor horizontally or vertically, reopen closed tabs and see unsaved changes.

## Editing and recovery

Include syntax highlighting, line numbers, automatic indentation, bracket matching, folding, multiple cursors, search and replace, regular expressions, jump to line, visible whitespace and code comparison. Defer intelligent completion, definition and reference navigation, debugging and integrated builds.

When an external change conflicts with unsaved edits, show the editor and disk versions side by side. Let the user merge or choose a version. Local history belongs to the application and its disk usage appears in the storage view.

## Agent interactions

Show reading, editing, changed and unreviewed states where observable. On hover, show the available agent identity, access time, operation, associated task and review status. A file change alone does not identify the agent.

For a selection, offer explanation, independent questions, sending to the lead or another agent, proposed edits, error review, related documents, Playground visualization and change history.

## File views

| Type | View |
|---|---|
| Markdown | Dedicated document editor |
| Source code | Code editor |
| Plain text | Text editor |
| JSON, YAML, TOML | Highlighted source and structured view |
| CSV | Table |
| PNG, JPG, WebP | Image preview |
| SVG | Source and safe preview |
| PDF | Document viewer |
| HTML | Source and isolated preview |
| Other binary files | File information and external application |

## Access rules

Operating system permissions govern the user's file access. For agents, check the applicable read, write or delete permission for each operation. Apply the checks to the actual target of a symbolic link.
