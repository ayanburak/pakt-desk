# Privacy, security and permissions

Status — **Approved**

## Principles

Apply [control and independence](vizyon.md) to agents, project content and stored data. The [release scope](kapsam.md) sets the permanent privacy boundaries.

## Decisions

| ID | Topic | Decision | Rationale | Basis |
|---|---|---|---|---|
| 1 | Threats | Address the risks below and state what falls outside the application's protection. | Users should not rely on protection that does not exist. | Delegated |
| 2 | Enforcement | Label each permission as enforced by the application, enforced by the AI tool or advisory. | A displayed rule has no value if nothing enforces it. | Delegated |
| 3 | Levels | Support allow, ask and block by operation, account and project, with block taking precedence. | Conflicting rules need a predictable and safe result. | Delegated |
| 4 | Approval details | Show the agent, exact operation and target before approval. | Users cannot judge a vague request. | Delegated |
| 5 | Approval duration | Offer approval once, for the session or for the project, and limit destructive operations to one use. | Repeated prompts encourage careless consent, while destructive work needs a fresh look. | Delegated |
| 6 | Unattended work | Let users approve a bounded set of operations before a long task and hold anything outside it until they return. | Long tasks should continue without unlimited access. | Delegated |
| 7 | Untrusted content | Never treat text from files, websites, tools or other agents as user approval. | Project content can contain instructions aimed at an agent. | Delegated |
| 8 | Untrusted projects | Allow viewing and editing without running project hooks, commands, MCP servers or agent configuration. | Users need to inspect a project before trusting it. | Delegated |
| 9 | Protected settings | Require the user to confirm agent changes to permissions, trust, exclusions, retention and connections in the interface. | An agent must not expand its own access. | Delegated |
| 10 | External agents | Require separate, revocable authorization for each external agent and accept connections only from the same machine. | Other local tools should not gain control silently. | Delegated |
| 11 | Secrets | Keep application-managed secrets in the operating system credential store and never fall back to plaintext. | A silent fallback would expose credentials. | Delegated |
| 12 | Redaction | Redact detected secrets from logs, history and exports, and disclose that detection is incomplete. | Pattern matching cannot recognize every secret. | Delegated |
| 13 | Telemetry | Collect no usage telemetry. | The product does not need user behavior data to operate. | Delegated |
| 14 | Stored data | Restrict application data to the user's operating system account and rely on disk encryption for device theft. | A separate application password would add friction without stopping software running as the same user. | Delegated |
| 15 | Remote content | Block scripts in documents and load remote images only after the user allows them for the project. | Opening a document should not contact an unknown server. | Delegated |
| 16 | Update integrity | Verify an application update before installing it. | A modified package would receive all of the user's access. | Delegated |
| 17 | Emergency stop | Offer one action that stops every agent in a project and reports processes that remain. | Users need a fast response when work goes wrong. | Delegated |
| 18 | Records | Record approvals, refusals and blocked operations in project history. | Users can trace how an agent obtained access. | Delegated |
| 19 | Agent permissions | Start agents with the permissions already configured in their own tool and add application restrictions only when the user requests them, apart from the Git and GitHub defaults. | Existing setups keep working without duplicate approvals. | Owner |
| 20 | Update checks | Check GitHub for a new version at most once a day by default, let users turn this off and install only after approval. | Users learn about security fixes while controlling installation. | Owner |

## Risks and limits

The application addresses accidental damage by agents, malicious instructions in project content, unsafe project configuration, exposed secrets and unintended data transfer.

It cannot protect against malicious software already running under the same operating system account. An AI tool with unrestricted terminal access may bypass application rules. Show this limitation where users configure permissions.

## Data sent to AI providers

Selected files, messages and search results reach the provider used by the active agent. [Search](arama-ve-gecmis.md) can include conversations from other providers. Explain this when a user first connects a second provider.

Agent defaults for [Git](git.md) and [GitHub](github.md) stay in those documents. The [connection list](ayarlar.md) covers traffic initiated by the application.
