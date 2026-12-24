# Subsystem contracts

Status — **Approved**

## Decisions

| ID | Topic | Decision | Rationale | Basis |
|---|---|---|---|---|
| 1 | Contract scope | Keep contracts small and focused on one responsibility. | Consumers should not depend on operations they do not use. | Delegated |
| 2 | Signatures | Keep method signatures in code and purposes in this document. | Two copies of a signature would drift apart. | Delegated |
| 3 | Client version | Negotiate a contract version when a client connects. | An updated interface may meet an older running core. | Delegated |
| 4 | Event order | Order events within a session and let clients resume from the last received event. | Reconnecting must not lose or duplicate messages. | Delegated |
| 5 | Errors | Return a stable error code, an English diagnostic and whether retrying is safe. | The interface needs to translate errors and avoid unsafe retries. | Delegated |
| 6 | Slow clients | Drop a client that stops reading and let it attach again. | One stuck window must not fill the memory of the core. | Delegated |
| 7 | Published form | Translate core records into a separate client contract. | A change inside the core should not reach clients unnoticed. | Delegated |

| 8 | Older core | A newer window asks an older core to leave, waits for its work to end and then starts the new core. The user can end the wait by stopping the work. | An update must not fail or silently end a running task. | Owner |
| 9 | Newer core | A window that meets a newer core asks the user to open the application again. | An old window left open must not end the core of the new version. | Delegated |

The published messages are defined in `crates/client/src/contract.rs`, which also generates the TypeScript types.

## Contracts

| Contract | Owner | Responsibility | Main users |
|---|---|---|---|
| `ProjectStore` | Workspace | Keep the list of known projects | Workspace |
| `SessionStore` | Sessions | Keep sessions and conversation steps | Sessions |
| `AccountStore` | Providers | Keep the accounts the user added and their order | Accounts |
| `AccountFinder` | Providers | Find tool setups on the computer without reading them | Accounts |
| `DraftStore` | Documents | Keep unsaved text | Documents |
| `RulingStore` | Decisions | Keep proposed and approved decisions with their history | Decisions |
| `ToolSetup` | Tool setup | Read and change the instructions, skills, hooks and servers of the tools without showing secrets | Setup |
| `EditStore` | Tool setup | Keep the earlier texts of changed tool files | Setup |
| `Installs` | Tool setup | Tell how a tool is installed, its newest version and the command that changes it | Setup |
| `ProviderAdapter` | Providers | Connect one AI tool to a session and read its history | Sessions |
| `AgentLink` | Providers | Control one open conversation | Sessions |
| `CapabilityReader` | Providers | Report what an installed tool supports | Sessions, clients |
| `UsageReader` | Providers | Read available quota information | Context, Agents |
| `ProcessHost` | Processes | Find and end child processes | Agents, Sessions, Git |
| `JobHost` | Processes | Run long commands that outlive the agent and the core | Sessions |
| `CheckpointStore` | Sessions | Preserve recoverable task state | Agents |
| `TaskLease` | Agents | Grant exclusive control of a task | Sessions |
| `PermissionPolicy` | Permissions | Evaluate a requested operation | Every changing subsystem |
| `ProjectFiles` | Files | List, read, save and watch permitted project files | Documents, Search, Playground |
| `SearchSource` | Search | Supply searchable records | Record owners |
| `SettingsReader` | Settings | Resolve an effective preference | Every configurable subsystem |
| `SecretStore` | Providers | Access application-managed secrets | Providers, GitHub |
| `Repository` | Git | Read the state, history and comparisons of a repository | Git |
| `PlatformServices` | Composition | Supply operating system operations | Infrastructure |

The code implements `ProjectStore`, `SessionStore`, `DraftStore`, `RulingStore`, `ProjectFiles`, `AccountStore`, `AccountFinder`, `CheckpointStore`, `ProviderAdapter`, `CapabilityReader`, `UsageReader`, `AgentLink`, `ProcessHost`, `JobHost`, `Repository`, `ToolSetup`, `EditStore` and `Installs`. The others are planned.

## Events

| Event | Publisher | Main listeners |
|---|---|---|
| `ProjectOpened`, `ProjectClosed` | Workspace | Search, History, Processes |
| `FileChanged` | Files | Documents, Search, History, Git |
| `SessionStateChanged` | Sessions | Agents, History, clients |
| `MessageReceived` | Sessions | Context, Search, clients |
| `ApprovalRequested`, `ApprovalResolved` | Permissions | Sessions, History, clients |
| `QuotaExhausted`, `QuotaRestored` | Providers | Agents, Sessions |
| `TaskTransferred` | Agents | Sessions, History |
| `DecisionActivated` | Decisions | Context, Search, History |
| `ProcessExited` | Processes | Agents, Sessions, History |
| `SettingChanged` | Settings | Affected subsystems |

Clients also hear when an agent changed the list of sessions or decisions. This news names only the project, and the client reads the list again.

Changing the responsibility of a contract or the meaning of an event requires an architectural decision. Additions belong in the same commit as their implementation.
