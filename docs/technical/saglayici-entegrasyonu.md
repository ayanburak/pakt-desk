# AI integration and MCP

Status — **Approved**

## Principles

Run the user's official tools through their supported interfaces. Provider rules can change, so review them before every public release.

## Decisions

| ID | Topic | Decision | Rationale | Basis |
|---|---|---|---|---|
| 1 | Official tools | Launch unmodified provider executables with the user's own sign-in. | Reusing subscription credentials elsewhere can violate provider terms. | Delegated |
| 2 | Credentials | Never read, copy or transmit provider session tokens. | The official tool should remain the only holder of its sign-in. | Delegated |
| 3 | Structured connection | Prefer each tool's structured interface and keep its terminal available. | Parsing terminal text is fragile, while some features exist only there. | Delegated |
| 4 | Capabilities | Detect capabilities per installed version and never infer them from the provider name. | CLI interfaces change frequently. | Delegated |
| 5 | Unknown events | Preserve unknown events, display them safely and continue where possible. | A CLI update should not hide output or stop a session. | Delegated |
| 6 | Compatibility tests | Test adapters against recorded exchanges and supported CLI versions. | Integration changes must be detectable without consuming quota on every run. | Delegated |
| 7 | Long jobs | Offer agents an MCP tool that starts long jobs under the core. | Core-owned jobs can survive an agent change. | Delegated |
| 8 | MCP server | Expose application functions through a local MCP bridge to the core. | Different agents can use the same functions and permissions. | Delegated |
| 9 | MCP identity | Give every connection a separate revocable identity. | Actions must be attributable to a session or external agent. | Delegated |
| 10 | Tool selection | Load only the MCP tool groups needed by a session. | Unused tool definitions consume context. | Delegated |
| 11 | Tool results | Return short results with references for further retrieval. | Large results can crowd out useful context. | Delegated |
| 12 | Account handoff | Allow automatic handoff to another of the user's accounts with the same provider, and explain the possible account risk before the user enables it. | The project owner needs uninterrupted long tasks, while other users should understand the provider terms. | Owner |
| 13 | Stopping | After stopping a turn, verify that its commands ended and offer to terminate any that remain. | A Codex command continued after its turn was interrupted. | Delegated |
| 14 | Command record | Record commands from tool events as well as approval requests. | Some tools run commands they consider safe without asking. | Delegated |
| 15 | Startup status | Show tool startup and MCP startup separately from the model response. | A slow MCP server can look like a slow model. | Delegated |
| 16 | Waiting | Offer agents a tool that returns when a core job ends. | Guessed sleep times hold a turn open longer than needed. | Delegated |
| 17 | Command tag | Give each agent an environment variable with its session ID and find its commands through it. | Commands inherit the tag and remain traceable after the agent or the core has ended. | Delegated |
| 18 | Asking first | Offer a per-session option to ask before commands and leave it off. | This applies [security decision 19](../product/guvenlik.md), and tools configured to never ask would otherwise show no approvals. | Delegated |
| 19 | Side questions | Run each side question as its own session in an empty folder with read-only access, and instruct the tool to use only the supplied text. | Project files and project instructions stay out, as [context decisions 9 and 10](../product/baglam.md) require. | Delegated |
| 20 | Tool of a side question | Ask a side question with the tool of the lead conversation. | The user already chose whose quota is used. | Delegated |

## Initial adapters

[Trial 03](../../experiments/03-provider-sessions/README.md) confirmed streaming, approval and resume through the interfaces below.

| Tool | Version inspected | Interface | Known risk |
|---|---|---|---|
| Codex CLI | 0.177.4 | `codex app-server` over standard input and output | The CLI labels it experimental and interruption can leave a command running |
| Claude Code | 2.1.356 | `claude -p` with streaming JSON input and output | Control messages are not described in the command help |
| Antigravity CLI | 1.6.2 | `agy acp` | Text arrives in larger parts |

The installed tools differ in what they allow. The application shows the first two differences before a session starts and the third in the window of the question.

| Ability | Codex | Claude Code | Antigravity |
|---|---|---|---|
| Ask before a command | Yes | Yes | Yes |
| Ask before changing a project file | Yes | Yes | No, it writes inside the project without asking |
| Side question without file access | Instructed | Enforced, all tools are removed | Instructed |
| Prove after a crash whether a message arrived | Yes | Yes | No, the message stays marked as uncertain |

Live sessions on 2026-12-22 covered approval, a killed core, the return of the history and a side question with Claude Code and Antigravity. In one of eight Antigravity side questions the tool answered that its model was not specified. The error did not return and its cause is unknown.

The history of Claude Code is read from its conversation files, because its structured interface offers no other way. Only messages are read. A session is found again only under the settings folder it was started with, so a changed `CLAUDE_CONFIG_DIR` hides earlier answers.

A command that clears its environment loses the tag. Codex starts its MCP servers this way, which keeps them out of the list. Claude Code and Antigravity pass the tag to their MCP servers but add a variable of their own only to commands, and the adapter tells them apart by it. Helper processes of the tool are recognized by the adapter.

Read-only access still lets Codex read files if it ignores the instruction. The application cannot prevent this. Codex also loads the user's own global instructions and MCP servers for a side question.

## Accounts and limits

An account is a settings folder of a tool. Codex takes it from `CODEX_HOME` and Claude Code from `CLAUDE_CONFIG_DIR`. Discovery looks directly below the home folder for the usual folder of each tool and for folders with a suffix, such as `.codex-2`. It checks which files exist and reads none of them. Antigravity has one sign-in for the whole computer.

Limits come from the tools themselves without starting a model. Codex answers `account/rateLimits/read` and Claude Code answers the undocumented control request `get_usage`. Both report the five-hour and weekly windows. Antigravity reports nothing through its interface, so its limits are shown as unknown. An answer is kept for one minute. Reading five real accounts at the same time took two seconds on 2026-12-23.

## Changing accounts

The incoming agent receives the messages of the user, the last answer, the outcome of each command, the changed files and the running commands. It checks them without the right to change anything. Codex runs in its read-only sandbox and Claude Code gets only the tools that read, search and list files. Antigravity enforces no such limit, so it cannot take over a task. The check succeeds only when the answer ends with an agreed line.

A conversation that changed accounts keeps a list of its earlier parts. Each part is still read from the history of its own account. When commands of the previous agent still run, its process stays until they end, because closing it could end them.

Codex stores the permissions of a conversation with it, so a conversation that began with the read-only check would stay read-only. The adapter asks Codex for the permissions that really apply and sends them with every message after a transfer.

A waiting session asks for the limits again when they should start over and then continues by itself. It keeps the core running without a window. After a restart of the computer it goes on once its project is opened.

## Long jobs

An agent reaches the jobs of its session through the tools `start_job`, `list_jobs`, `wait_for_job` and `stop_job`. The bridge is configured only for the sessions of this application and never written into the settings of a tool. Each open agent has its own key, which ends together with it. During the check before a transfer the key only allows reading. Antigravity offers no such setting for one session, so it works without jobs.

A job runs outside the sandbox of the tool. The user therefore approves every job in the conversation, even when the settings of the tool allow everything.

Each job is watched by a small process of its own that writes down the output and the exit code. The job goes on when the agent, the window or the core ends. It ends with the computer. A job without an exit code is reported as lost. Results are removed after thirty days.

Nobody wakes an agent when a job ends. The agent waits with `wait_for_job`, or the user sends a message.

## Live trials of a transfer

On 2026-12-23 a job of 45 seconds was started, its agent stopped and the task handed over. Three pairs passed: Codex to Codex, Claude Code to Claude Code and Codex to Claude Code. The job ran once, the latest message arrived unchanged and the new agent finished the task. The check took 6 to 21 seconds. The first run between two Codex accounts revealed the stored permissions described above. A really exhausted limit has not been observed yet.

## Provider rules reviewed on 2026-12-22

- [Anthropic](https://code.claude.com/docs/en/legal-and-compliance) allows users to sign in to the unmodified Claude Code binary. It prohibits third-party products from intermediating subscription credentials. How this applies to a local application launching the binary is not stated explicitly.
- [Google](https://antigravity.google/docs/faq) allows a third-party interface around the unmodified Antigravity tool. It prohibits using its credentials directly in other software.
- [OpenAI](https://openai.com/policies/terms-of-use/) prohibits circumventing rate limits. The terms do not mention switching between a user's own accounts.

This is a reading of public documents and not legal advice. Do not use provider names or logos as product branding.

## MCP tool groups

| Group | Examples |
|---|---|
| Search | Find records and retrieve a selected source |
| Decisions | Read active decisions and submit a proposal |
| Playground | Create, update and present an item |
| Tasks | Read, create and update a task |
| Settings | Read and change application preferences |
| Processes | Start, inspect, wait for and stop a core-owned job |
| Sessions | Send a message or result to an authorized session |

An agent cannot approve its own proposal. Apply the [security rules](../product/guvenlik.md) to every call.
