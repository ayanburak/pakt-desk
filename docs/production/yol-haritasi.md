# Roadmap

Status — **Draft**

## Decisions

| ID | Topic | Decision | Rationale | Basis |
|---|---|---|---|---|
| 1 | Order | Test the riskiest assumptions first, then deliver the document and lead chat workflow. | This is the center of the product and its strongest difference. | Delegated |
| 2 | Active work | Keep one milestone active at a time. | Parallel milestones hide unfinished work. | Delegated |
| 3 | GitHub scope | Include issues, local boards and basic pull requests in v1.0 and defer the remaining GitHub views to later 1.x releases. | GitHub already provides them while the core workflow has no replacement. | Delegated |
| 4 | Agent meetings | Consider [agent decision 17](../product/ajanlar.md) after v1.0. | Reliable single-agent coordination must come first. | Delegated |
| 5 | Daily use | Use the application for its own development from the first alpha. | Real use exposes problems before public release. | Delegated |

## Milestones

| Milestone | Result |
|---|---|
| M0 Prototype | Answers to the technical questions below |
| M1 Walking skeleton | A minimal path from interface through core to storage and one provider, with automated checks |
| M2 Vertical slice | A finished document and lead chat workflow with an independent question |
| M3 First alpha | The [first usable alpha](../product/kapsam.md) with all three tools |
| M4 Continuity | Multiple accounts, quota status, checkpoints and handoff |
| M5 Coordination | Decisions, context tools, auxiliary sessions and subagents |
| M6 Setup management | Tool installation, instructions, skills, hooks and MCP |
| M7 Project work | Local tasks, Git and basic GitHub integration |
| M8 Memory and Playground | Search, timeline, Playground, storage and cleanup views |
| M9 Beta | Defect correction, accessibility, translation, packaging and guides without new features |
| M10 Stable release | Version 1.0 |

## Prototype questions

| Trial | Question | Success condition |
|---|---|---|
| 01 Shell | Does Tauri meet the memory and startup targets with a terminal and long conversation? | Targets met on the reference configuration, with readable output and no lost terminal text |
| 02 Markdown | Can a visual edit preserve the rest of the source? | Untouched parts remain identical across a representative document set |
| 03 Providers | Can each tool stream, request approval, stop and resume through a structured interface? | Each action demonstrated or recorded as unsupported |
| 04 Continuity | Can work survive an interface crash and an agent change? | A core-owned job continues once, without repeated commands |
| 05 Playground | Can untrusted content remain isolated? | Attempts to reach files, network and application data are blocked |

[Trial 03](../../experiments/03-provider-sessions/README.md) passed on 2026-12-22 for the basic session flow. [Trial 04](../../experiments/04-continuity/README.md) passed on the same date, with a real exhausted quota and command cleanup still untested. [Trial 02](../../experiments/02-markdown/README.md) passed on the same date for saving edits. [Trial 01](../../experiments/01-shell/README.md) met the opening, memory and terminal targets on 2026-12-22. The owner accepted writing comfort and scrolling. [Trial 05](../../experiments/05-playground/README.md) passed on 2026-12-22. The owner approved the [prototype gate](kapilar/02-prototip.md) on the same date, and M1 began.

M1 was completed on 2026-12-22 after the owner tried the window. It took a little over an hour from the first commit after the gate to the merge, with the assistant writing the code. Codex can be started, stopped and resumed, its commands can be approved, commands left running are found and ended, and sessions survive a closed window and a killed core.

M2 was completed on the same date after the owner tried the window. Building it took about half an hour. Documents can be edited as formatted text or source, saved without touching other lines and compared when an agent changed them meanwhile. Selected text can go to the lead agent or to a side question.

Automated tests cover both milestones with a stand-in, and short live sessions confirmed them with Codex 0.177.4. The [design and proof gate](kapilar/03-tasarim-ve-kanit.md) was approved on the same date, and M3 began.

M3 was built on 2026-12-22 in about an hour and a half, and the owner tried the window on the same date. Codex, Claude Code and Antigravity can lead a session, all files of a project open in tabs, code can be edited, the Git view shows changes and history, closing during work offers three choices and a newer window replaces an older core. Tests cover all three tools with stand-ins, and short live sessions confirmed Claude Code 2.1.356 and Antigravity 1.6.2.

M4 was built on 2026-12-23. On 2026-12-24 the owner tried it and approved its completion, and an agent tried accounts, limits, transfers and long jobs through the interface with stand-ins. Sessions run on chosen accounts whose limits are shown. When an account is used up, the session asks, waits for the limit or moves to another account that checks the work first. Long commands can run under the core and survive that change. Tests cover this with stand-ins, and live transfers confirmed it between two Codex accounts, between two Claude Code accounts and from Codex to Claude Code.

M5 was built on 2026-12-24. An agent can propose a decision that rests on the words of the user, and the approved text goes into a Markdown document. The lead agent can hand parts of its task to helpers on other accounts after the user approves each start. Running helpers appear below their lead and can be stopped. The context use reported by a tool is visible, and the answer to a side question can be passed to the lead. Tests and a trial of the interface cover this with stand-ins, and live sessions confirmed it with Codex and Claude Code. The owner approved the merge on the same date.

M6 was built on 2026-12-24. A setup view shows the instructions, skills, hooks and MCP servers an account uses in a project, with shared files, broken links and missing programs. Files can be changed after a look at the difference and the affected accounts, and earlier texts can be brought back. Skills and servers can be turned off where the tool allows it. Tools can be installed and updated after their command was shown. Tests and a trial of the interface cover this with stand-ins, and the list was read on a real setup of six accounts without changing it. No real tool was installed or updated by the application yet. Removal, visual editors, version pinning and portable packages are not part of this milestone.
