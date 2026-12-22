# AI providers and accounts

Status — **Approved**

## Principles

Apply [control and independence](vizyon.md) to provider selection and task continuity. A provider supplies a service, a tool connects to that service, and an account identifies a particular sign-in. One provider can offer multiple tools and one tool can serve multiple accounts.

## Decisions

| ID | Topic | Decision | Rationale |
|---|---|---|---|
| 1 | Initial tools | Target Codex CLI, Claude Code and Antigravity CLI. | Users can retain their existing workflows. |
| 2 | Integration | Give each tool its own adapter behind a common provider interface. | New tools should require few changes elsewhere. |
| 3 | Access | Prioritize CLI subscriptions and offer optional API access. Never switch to a paid API automatically. | Users control how usage is billed. |
| 4 | Discovery | Discover installations and let users select accounts to add. | Users decide which existing configurations to connect. |
| 5 | Registration | Support all registration paths below. | Custom commands and directory layouts should remain usable. |
| 6 | Count | Impose no fixed application limit on account count. | Provider rules and technical limits still apply. |
| 7 | Account details | Expose the account fields below when available. | Users need to distinguish accounts and inspect their configuration. |
| 8 | Isolation | Separate credentials and sessions while allowing explicit sharing of suitable settings. | Shared tools should not mix account identities. |
| 9 | Credentials | Use native CLI authentication and the operating system credential store for new secrets managed by the application. | Existing credentials need no second copy. |
| 10 | Usage | Show the usage information each provider exposes. | Users can plan long tasks across accounts. |
| 11 | Refresh | Refresh on opening the usage view and as needed, with optional periodic checks. | Idle accounts need no continuous polling. |
| 12 | Quota exhaustion | Support both immediate subscription handoff and automatic continuation after reset as described below. | Long tasks should survive hourly or weekly limits without manual copying or supervision. |
| 13 | Selection | Choose a model per session. A preferred subscription is optional and never mandatory. | Users frequently alternate between subscriptions. |
| 14 | Capabilities | Show the capabilities and limitations of each integration. | Users can see why an action is unavailable. |
| 15 | Diagnostics | Provide user-initiated account health checks and request separate approval for repairs. | Diagnosis should leave working configurations intact. |
| 16 | Removal | Separate unlinking, signing out and deleting local account data. | Users can disconnect an account without losing shared files. |
| 17 | Availability | Disable affected agent features while keeping the rest of the project usable during an outage. | Local work can continue independently. |

## Long tasks and quota exhaustion

Users can choose either behavior for a long task before leaving it unattended. An exhausted hourly or weekly quota is distinct from a network outage or authentication failure.

- **Hand off immediately.** When the limit is reached, transfer the task to another subscription authorized by the user. Preserve the exact latest user message, earlier instructions still in force, work already performed, changes, results, pending actions and the point of interruption. The incoming agent must check the actual workspace and take control of running scripts and terminal jobs. Close the previous agent's terminal only after verifying that the handoff succeeded and the jobs will survive. Keep the original account signed in.
- **Wait and resume.** Keep the task on the same subscription. When capacity returns, automatically resume from the interruption point without another user message. Check what finished or changed while waiting before issuing more commands.

The acceptance target is continuity of the actual work, including in-flight commands. Reopening a conversation alone does not meet it. Avoid duplicate execution and simultaneous control by both agents. If continuity cannot be verified, preserve the running work and show what remains unresolved. Show any limitation before offering unattended operation. These are product requirements subject to per-tool validation.

## Account controls and data

Show which commands and directories discovery inspects. Accept an installation, terminal command, executable path, custom configuration directory, new account setup or supported API key.

Account details include display name, description, provider, tool, access type, available plan, optionally masked email, color, icon, launch command, configuration location, optional model preference, usage status, last use and linked projects. Show any model preference as a suggestion for the session choice. Remembering a [workspace selection](kullanicilar.md) does not create a mandatory default.

Expose remaining allowances, reset times, daily and weekly usage, model breakdown, token consumption, API costs, active session counts and usage history where available. Mark unavailable values explicitly.

Show support for chat, session restoration, context reporting, quota reporting, subagents, MCP, model switching and each continuity mode separately. Distinguish supported, partial, unsupported, unknown, version-dependent and configuration-dependent features.

## Diagnostics and cleanup

Check executable presence, version, configuration access, sign-in state, required files, hook connections, MCP settings, symbolic links, permission conflicts and provider reachability.

Unlinking removes the application connection. Signing out uses the provider's supported logout mechanism. Before deleting selected local data, show paths, shared files and other affected accounts and request confirmation.
