# System architecture

Status — **Approved**

## Principles

The interface can close or fail without taking agent work with it. Every piece of state has one owner and every subsystem depends on contracts.

## Decisions

| ID | Topic | Decision | Rationale | Basis |
|---|---|---|---|---|
| 1 | Processes | Run the core as a separate process from the desktop interface. | Background work must survive an interface crash. | Delegated |
| 2 | Core lifetime | Start one core per user on demand and exit when no client or task needs it. | Idle use should consume no resources. | Delegated |
| 3 | Local connection | Connect clients through a user-only local socket and open no network port. | Other users and machines must not reach the core. | Delegated |
| 4 | Clients | Treat the desktop interface, terminal command and MCP bridge as clients of the same core. | One set of rules covers every entry point. | Delegated |
| 5 | Layers | Point dependencies inward from infrastructure and clients to application and domain. | Business rules should not depend on a database or provider. | Delegated |
| 6 | Ownership | Give each data type one owning subsystem that performs every write. | Competing writers create inconsistent state. | Delegated |
| 7 | Communication | Use commands for changes, queries for reads and events for completed changes. | Callers can tell whether an operation changes state. | Delegated |
| 8 | Composition | Construct and connect subsystems in one place through dependency injection. | Implementations can change without searching for hidden dependencies. | Delegated |
| 9 | Failure limits | Contain a subsystem failure, mark the feature unavailable and keep unrelated features running. | One broken provider should not block document work. | Delegated |
| 10 | Concurrency | Use bounded queues and cancellable tasks, and keep slow work away from interactive requests. | Agent output can arrive faster than the interface can display it. | Delegated |
| 11 | On-demand loading | Initialize optional subsystems on first use. | Disabled features should add no startup cost. | Delegated |
| 12 | Platform services | Put process, credential, notification, trash and path operations behind platform contracts. | Windows and macOS support should not change domain rules. | Delegated |
| 13 | Extension points | Provide compile-time contracts for providers, viewers and importers, without loading external plugins in v1.0. | This prepares for extensions without committing to a public plugin API. | Delegated |
| 14 | Logs | Attach a correlation ID to work crossing subsystem boundaries. | An agent failure can then be traced through the system. | Delegated |

## Layers

| Layer | Responsibility | May depend on |
|---|---|---|
| Domain | Rules, entities and state transitions | Nothing outside the domain, apart from deriving the stored form |
| Application | Use cases and contracts | Domain |
| Infrastructure | Files, database, Git, providers and platform services | Application and domain |
| Core process | Composition and translation into the published contract | Every layer |
| Clients | Desktop, terminal command and MCP bridge | Published client contract only |

## Subsystems

| Subsystem | Sole responsibility |
|---|---|
| Workspace | Project identity, folders and trust |
| Files | File access, saving and local history |
| Documents | Document structure, annotations and review |
| Providers | Accounts, capabilities and provider connections |
| Sessions | Conversations, state and checkpoints |
| Processes | Child processes and terminals |
| Agents | Leadership, delegation and handoff |
| Context | Measurement, budgets and packages |
| Decisions | Proposals, approvals and versions |
| Tasks | Local tasks and boards |
| Playground | Items, versions and isolation policy |
| Git | Local repository operations |
| GitHub | Remote project data and actions |
| Tool setup | Installations, instructions, skills, hooks and MCP definitions |
| Search | Index and queries |
| History | Timeline and review state |
| Settings | Preferences and overrides |
| Permissions | Policy evaluation and approval records |

## Failure boundary

An interface failure leaves the core and its tasks running. A core failure can end connected agents and terminals, while jobs started in their own session continue. On restart, recover sessions from checkpoints and identify unfinished work before resuming it.

## Requirement trace

| Requirement | Architectural decisions |
|---|---|
| [Background tasks survive interface failure](../product/gereksinimler.md) | 1, 9 |
| [Quit completely when idle](../product/kullanicilar.md) | 2 |
| [Agents can change settings](../product/ayarlar.md) | 3, 4, 7 |
| [Memory and startup targets](../product/gereksinimler.md) | 10, 11 |
| [Provider independence](../product/vizyon.md) | 5, 13 |
| [Multiple platforms](../product/kimlik.md) | 12 |
| [Central process ownership](../product/sohbet.md) | 1, 6 |
