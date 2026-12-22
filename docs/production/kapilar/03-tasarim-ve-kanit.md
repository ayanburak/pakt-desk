# Gate report: design and proof

Status — **Awaiting the owner's decision**

Date — 2026-12-22

Decision — **Open**

## Exit conditions

| Condition | Evidence | Result |
|---|---|---|
| Prototype questions have measured answers | [Prototype gate](02-prototip.md) | Met |
| The walking skeleton works | Automated checks, live sessions with Codex and the owner's trial on 2026-12-22 | Met |
| The vertical slice works | Automated checks, live sessions with Codex and the owner's trial on 2026-12-22 | Met |
| Technical documents are approved | Seven documents in [technical design](../../README.md#technical-design) | Waiting for the owner |

Approval covers the decisions in the technical documents. Much of what they describe belongs to later milestones and has no code yet, including the terminal, MCP, Git, quota handling and agent handoff.

## Changes to the design

- Keep the published client contract separate from the core records.
- Read answers and command output from the provider history instead of storing a second copy.
- Find commands left behind through a tag in their environment.
- Run each side question as its own session in an empty folder.
- Compare a document with the version the edit began with before every save.

## Open items carried forward

- Memory with an open document in the Tauri window has not been measured. The window used 245 to 247 MB of the 300 MB target before a document was loaded.
- Codex can read files during a side question if it ignores its instruction.
- Closing the window during active work does not yet offer the choice required by [workflow decision 7](../../product/kullanicilar.md).
- An updated interface refuses to work with an older running core instead of negotiating a version.
- Only Codex is connected. Claude Code and Antigravity have been tested in the trials alone.
- The dependency licence check and the GitHub workflow have never run.
- A real exhausted quota has not been observed.
- The product has no name, and similar products have not been tried.

## Duration

M1 took a little over an hour. M2 took about half an hour to build, followed by the owner's trial. Neither milestone had an estimate to compare with. Both were small and written by the assistant, so they say little about the length of later milestones.

## High risks

| Risk | State at this gate |
|---|---|
| R-001 Scope | Still high. Eight milestones remain. |
| R-003 Provider updates | Still high. The adapter was tested with one Codex version, and installed versions are not yet checked for what they support. |

## Recommendation

**Proceed** to construction after the technical documents are approved. No open item blocks the next milestone. Measure memory with an open document at the start of M3, because the editor uses the remaining margin.
