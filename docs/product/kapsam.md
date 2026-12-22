# Release scope

Status — **Approved**

| ID | Decision | Rationale |
|---|---|---|
| 3 | Target the stable release scope below for v1.0. | Intermediate releases let users work with the product before every feature is ready. |
| 4 | Start with the first usable alpha described below. | Daily work can test the main workflow early. |
| 5 | Defer the listed features beyond v1.0. | Limiting the first release keeps delivery manageable. |
| 6 | Apply the permanent boundaries below to every release. | Users retain control of their work environment and data. |
| 7 | Load features on demand and let users disable them. | Unused features should consume fewer resources without complicating installation. |

## Local task management

The product includes [local tasks and boards](github.md) for projects with or without GitHub.

## First usable alpha

- Open projects and work in local workspaces.
- View and edit documents.
- Browse files.
- Start sessions with existing Codex, Claude Code and Antigravity accounts.
- Chat with the lead agent.
- Ask a separate question without adding the exchange to the lead conversation.
- Inspect a local Git repository in a basic visual view.
- Resize panels.

## Stable release target

The following targets build on the alpha. Provider capabilities still need technical validation.

| Area | Target |
|---|---|
| Workspaces | Open any folder and manage projects. |
| Documents | Read Markdown and edit it visually or as source. |
| Files | Manage files and make basic code edits. |
| Providers | Integrate Codex, Claude Code and Antigravity. |
| Accounts | Discover existing installations and support multiple accounts. |
| Installation | Install supported AI tools. |
| Chat | Provide a shared interactive chat interface across providers. |
| Agents | Manage the lead agent, auxiliary sessions and supported subagents. |
| Context | Inspect context and ask independent questions. |
| Configuration | Manage skills, hooks, MCP servers, profiles and permissions. |
| Decisions | Review and approve decisions and inspect their history. |
| Playground | View content produced by AI agents. |
| Git | Manage local repositories. |
| GitHub | Provide basic project and repository integration. |
| Search | Search across a project from one place. |
| Auditability | Inspect data locations, storage use and activity history. |
| Interface | Customize the panel layout. |

## Deferred beyond the stable release target

Deferral leaves these features open for later consideration.

- Real-time team collaboration
- Cloud synchronization across devices
- Mobile app
- Browser access
- Plugin marketplace
- Paid features and billing
- Freehand drawing in the Playground
- Visual automation builder
- Enterprise user and organization management
- Installation and management of local AI models
- Read-only view of a whole project at an earlier date

## Permanent boundaries

- Keep the workspace usable without an application account.
- Keep local workflows available offline. Online services such as hosted AI and GitHub may require a connection.
- Never collect data without the user's knowledge.
- Keep the application free of advertising.
- Never lock user files into a proprietary application format.
- Obtain permission before changing the user's existing setup.
- Never send data to third parties without the user's knowledge.
