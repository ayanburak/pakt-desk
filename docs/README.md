# Documentation

Status — **Draft**

## Product

| Document | Covers | Status |
|---|---|---|
| [Product identity](product/kimlik.md) | Audience, distribution, languages and extension support | Draft |
| [Product vision](product/vizyon.md) | Product description and feature tests | Approved |
| [Release scope](product/kapsam.md) | Alpha and stable targets, exclusions and modularity | Approved |
| [Users and workflows](product/kullanicilar.md) | User profiles, scenarios, startup, exit and session restoration | Approved |
| [Workspaces and project management](product/calisma-alanlari.md) | Project folders, trust, settings, launch commands and activity | Approved |
| [File management and code editing](product/dosya-yonetimi.md) | Explorer, editing, previews, recovery and agent access | Approved |
| [Documents and Markdown editing](product/belge-sistemi.md) | Reading, editing, discussions, review and document health | Approved |
| [AI providers and accounts](product/saglayicilar.md) | Account controls, quota handling, task handoff and diagnostics | Approved |
| [AI tool installation and configuration](product/kurulum.md) | Installation, updates, settings, backups, repair and removal | Approved |
| [Instructions, skills, hooks and MCP](product/yonergeler.md) | Resource management, profiles, session inspection and change history | Approved |
| [Chat and sessions](product/sohbet.md) | Conversation controls, branching, task continuity and history | Approved |
| [Lead agents, auxiliary sessions and subagents](product/ajanlar.md) | Delegation, context sharing, monitoring and intervention | Approved |
| [Context management and independent questions](product/baglam.md) | Measurements, budgets, independent threads, recovery and optimization | Approved |
| [Decision management and user approval](product/kararlar.md) | Decision evidence, review, replacement and objections | Approved |
| [Playground](product/playground.md) | Interactive results, comparison, feedback, isolation and export | Approved |
| [Local Git management](product/git.md) | History, staging, branches, review, agent permissions and recovery | Approved |
| [GitHub integration and local tasks](product/github.md) | Boards, delegation, remote operations, permissions and offline drafts | Approved |
| [Search, history and project timeline](product/arama-ve-gecmis.md) | Search, indexing, timeline, change review and retention | Approved |
| [Application settings, storage and auditability](product/ayarlar.md) | Preferences, storage, cleanup, backup, diagnostics and removal | Approved |
| [Performance and quality requirements](product/gereksinimler.md) | Performance, scale, reliability and measurement | Draft |
| [Privacy, security and permissions](product/guvenlik.md) | Threats, permissions, approvals, secrets and data boundaries | Approved |

## User experience

| Document | Covers | Status |
|---|---|---|
| [Visual identity and design language](ux/tasarim.md) | Style, themes, colour roles and typography | Approved |
| [Interface layout and interaction](ux/arayuz.md) | Panels, navigation, conversation layout and interaction rules | Approved |
| [Interface draft](ux/taslak.html) | Interactive page used to choose the layout and appearance | Reference |
| [Customization and accessibility](ux/erisilebilirlik.md) | Keyboard use, scaling, screen readers and preferences | Approved |
| [Language and localization](ux/dil.md) | Language selection, translation and regional formats | Approved |

## Technical design

| Document | Covers | Status |
|---|---|---|
| [Technical foundation](technical/teknik.md) | Languages, frameworks, storage, packages and validation | Approved |
| [System architecture](technical/mimari.md) | Processes, layers, subsystems, failures and extension points | Approved |
| [Main flows and lifecycle](technical/akis.md) | Startup, messages, handoff, states and recovery | Approved |
| [AI integration and MCP](technical/saglayici-entegrasyonu.md) | Provider adapters, provider rules and MCP tools | Approved |
| [Data model and storage](technical/veri.md) | Ownership, storage, identity and migration | Approved |
| [Subsystem contracts](technical/arayuzler.md) | Contracts, events, errors and versioning | Approved |
| [Repository structure and naming](technical/klasor.md) | Directories, dependency checks and naming | Approved |

## Production

| Document | Covers | Status |
|---|---|---|
| [Development and release process](production/surec.md) | Tests, automation, branches, contributions and releases | Approved |
| [Stages and gates](production/asamalar.md) | Current stage, exit conditions and gate decisions | Approved |
| [Concept gate](production/kapilar/01-konsept.md) | Evidence and decision to begin the prototype | Final |
| [Prototype gate](production/kapilar/02-prototip.md) | Trial results and decision to begin the walking skeleton | Final |
| [Design and proof gate](production/kapilar/03-tasarim-ve-kanit.md) | Evidence from the first two milestones and the decision to begin construction | Final |
| [Roadmap](production/yol-haritasi.md) | Milestones and prototype questions | Draft |
| [Work tracking](production/pano.md) | Board, readiness, completion and priorities | Approved |
| [Risk register](production/riskler.md) | Current risks, responses and early signs | Updated continuously |
| [Needs and market analysis](production/analiz.md) | Position, similar products and needs to prove | Draft |
| [Decision change log](production/karar-kaydi.md) | Previous decisions, replacements and reasons for changes | Updated continuously |

The code starts at the [project README](../README.md).

## Editorial rules

- Give each fact one authoritative source. Link to that source wherever the fact matters.
- Keep numerical scope targets in `product/kapsam.md`.
- Record only current decisions. Track open questions and unwritten topics as issues on the project board.
- Start each document with its status. A draft is incomplete, but its recorded decisions are binding. An approved document is complete and requires the project owner's approval to change.
- Give each decision a permanent number. Cite it by document and number. Mark retired decisions as removed and log the reason.
- Include a one-sentence rationale for every decision. Omit rejected alternatives.
- Where a table has a Basis column, `Owner` marks a decision made by the project owner and `Delegated` marks one made on the owner's behalf. Both are binding. The owner can change a delegated decision at any time.
- When a decision changes, record its previous value, replacement and reason in `production/karar-kaydi.md`, newest first. Omit initial decisions from that log.
- Keep completed gate reviews unchanged.
- Update this index in the same commit that adds, moves or changes the status of a document.
- Once a data file defines settings or catalog entries, replace the corresponding table with a link to the file.
