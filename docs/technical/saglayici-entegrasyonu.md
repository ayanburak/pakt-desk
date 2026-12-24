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

## Decisions

The lead agent hands in a proposal with `propose_decision` and goes on without waiting. It names a title, the wording, the document and a quote from the user. The core looks for the quote in the messages of the user and stores that message with the proposal. It refuses a quote it cannot find, and text the user only quoted from a document does not count. An agent therefore cannot invent the words of the user.

Only the interface can approve. The user sees the original message beside the wording and can change the title, the wording and the document first. `list_decisions` gives agents the decisions in force and tells them when a document was edited afterwards.

## Helper agents

The lead agent gives a part of its task to another agent with `start_helper` and can name one of the accounts from `list_accounts`. The user approves every start in the conversation of the lead agent and sees the tool, the account and the whole task. The settings of a tool cannot skip this question.

A helper is a session of its own in the same folder and inherits the approval mode of its lead. It sees only its task. The lead receives the last answer of the helper, cut after 6,000 characters, through `wait_for_helper` or `list_helpers`. The rest stays in the conversation of the helper, which the user can open. A helper can start long jobs and read decisions. It cannot start helpers or propose decisions, because its instructions were written by an agent.

A helper goes on when the lead agent stops, and the user can stop each one in the sidebar. Nobody wakes the lead when a helper ends. Nothing keeps two agents from changing the same file at the same time. Antigravity can be a helper but cannot start one, because it offers no bridge for one session.

## Context use

The application shows only what a tool reports. Codex sends `thread/tokenUsage/updated` with the tokens of the last request and the size of the window. Claude Code reports the tokens with each answer and the size of the window in `modelUsage` at the end of a turn, as its [SDK reference](https://code.claude.com/docs/en/agent-sdk/typescript) describes. Antigravity reports nothing. The value is not stored, so it is unknown after a restart until the next turn ends.

## Setup of the tools

The setup view lists what an account would use in the open project. The places come from the documentation of the tools. A listed file is configured, which is no proof that a model received it. The state is unknown where the rule is not documented or depends on an answer given in the tool, such as trust in a hook. Hooks are listed and never run. What plugins bring is not listed yet.

| Tool | Skills are turned off through | MCP servers are turned off through |
|---|---|---|
| Codex | `skills.config` in `config.toml` | `enabled` in `config.toml` |
| Claude Code | `skillOverrides` in `settings.json` | Not offered. The running tool rewrites `.claude.json`, and a change from outside could get lost |
| Antigravity | Not offered by the tool | `disabled` in `mcp_config.json` |

Only a file that an account really uses can be opened. A change goes to the real file behind a link. The accounts that use it and the difference are shown before it is saved. A save is refused when the file changed meanwhile or is no valid JSON or TOML.

Secrets are recognized by the name of their setting or the form of a key, and are replaced by their place, such as `[hidden env.API_KEY]`. The value is read again from the file when the text is saved. A secret in a comment, in a Markdown file or under an ordinary name is not recognized.

The newest version is asked for only when the user wants to know. An update command is offered only for a kind of installation the application knows. A tool that was unpacked by hand is updated by hand, because its own updater could put a second copy beside it. An installation is refused while an agent of the same tool works, and it goes on when the window closes.

## Live trials of a transfer

On 2026-12-23 a job of 45 seconds was started, its agent stopped and the task handed over. Three pairs passed: Codex to Codex, Claude Code to Claude Code and Codex to Claude Code. The job ran once, the latest message arrived unchanged and the new agent finished the task. The check took 6 to 21 seconds. The first run between two Codex accounts revealed the stored permissions described above. A really exhausted limit has not been observed yet.

## Live trial of decisions and helpers

On 2026-12-24 two short sessions ran at the same time, one led by Codex with a helper on Claude Code and one the other way round. Both agents proposed the decision of the user in the wording of the user, waited for the helper and answered with the word only the helper had read. The approved texts reached their documents. All four sessions reported their context use. The sessions took 23 and 30 seconds. Antigravity was not part of this trial.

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
