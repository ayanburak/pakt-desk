# Application settings, storage and auditability

Status — **Approved**

## Principles

Apply [user control](vizyon.md) to the application's own preferences and data, including [workspace overrides](calisma-alanlari.md). Users should be able to see what the application stores, where it is and how to remove it.

## Decisions

| ID | Topic | Decision | Rationale | Basis |
|---|---|---|---|---|
| 1 | Agent access | Users can ask authorized agents running inside or outside the application to inspect and change every configurable application preference, including global defaults and project-specific overrides. | Users should be able to adjust their own working environment from the agent they are already using. | Owner |
| 2 | Organization | Provide one searchable settings view grouped by category, with advanced settings shown on demand. | Users should not have to guess where a preference lives. | Delegated |
| 3 | Origin | Show each effective value, whether it comes from the default, global or project level, and a way to return to the inherited value. | Overrides are confusing when their source is hidden. | Delegated |
| 4 | Applying changes | Apply changes immediately where possible and identify those that need a restart. | Users can see the effect while adjusting a preference. | Delegated |
| 5 | Change history | Record the previous and new values, time and actor, and support undo. | Users need to reverse a change made by an agent. | Delegated |
| 6 | Shared path | Apply the same validation and history to changes from agents and the interface. | An agent must not create a state that the interface would reject. | Delegated |
| 7 | Reset | Reset one setting, a category or all settings without deleting user data. | Repairing preferences should not risk stored work. | Delegated |
| 8 | Storage view | Show every data category with its path, size, purpose and whether it can be rebuilt. | Users can judge what is safe to remove. | Delegated |
| 9 | Locations | Follow operating system conventions and separate settings, user data and caches. | Standard locations make data easier to find, back up and remove. | Delegated |
| 10 | Cleanup | Preview the affected paths and reclaimed space, and require confirmation before removing data that cannot be rebuilt. | Clearing a cache and deleting history carry different risks. | Delegated |
| 11 | Automatic cleanup | Automatically remove only rebuildable data and records past their retention limit. | Unexpected cleanup must not destroy user work. | Delegated |
| 12 | Backup | Create backups on request and before changes to the storage format, and preview a restore before applying it. | An application update should remain recoverable. | Delegated |
| 13 | Portability | Export and import settings and selected data in documented formats, excluding credentials. | Users can move without relying on the application or exposing secrets. | Delegated |
| 14 | Connections | List the services contacted by the application, with the time and purpose. | Users can verify the application's data boundaries. | Delegated |
| 15 | Diagnostics | Keep size-limited local logs, redact known secrets and share them only when the user chooses. | Troubleshooting should not require automatic reporting. | Delegated |
| 16 | Removal | List every application-owned path, let users keep or delete each category and verify the result. | The application should meet the same removal standard it applies to AI tools. | Delegated |

## Limits of observation

AI tools make their own network connections. Label their activity as outside the application's connection record unless it can be observed reliably.

A system package manager can remove the program without running the application's cleanup. Offer data removal inside the application beforehand and document the remaining paths.

## Example

A user asks an external agent to hide an advanced section of the Git view for the current project. The change affects the application's view for that project and leaves other projects and the repository's Git configuration untouched. The settings history identifies the agent and offers undo.
