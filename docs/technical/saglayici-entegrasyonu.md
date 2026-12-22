# AI integration and MCP

Status — **Draft**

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

## Initial adapters

The local versions below expose these interfaces in their command help. Behavior still needs testing.

| Tool | Version inspected | First interface to test | Known risk |
|---|---|---|---|
| Codex CLI | 0.177.4 | `codex app-server` over standard input and output | The CLI labels it experimental |
| Claude Code | 2.1.355 | `claude -p` with streaming JSON input and output | Permission and interruption behavior need validation |
| Antigravity CLI | 1.6.1 | `agy acp`, then streaming JSON | Users have reported missing output outside a terminal |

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
| Processes | Start, inspect and stop a core-owned job |
| Sessions | Send a message or result to an authorized session |

An agent cannot approve its own proposal. Apply the [security rules](../product/guvenlik.md) to every call.
