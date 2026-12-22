# Technical foundation

Status — **Draft**

## Principles

Choose technology against the [performance requirements](../product/gereksinimler.md). Items marked for validation below must pass a prototype before product code depends on them.

## Decisions

| ID | Topic | Decision | Rationale | Basis |
|---|---|---|---|---|
| 1 | Desktop shell | Use Tauri 2 with the operating system web engine. | Electron exceeds the download target before application code is added. | Owner |
| 2 | Core language | Write the core in stable Rust. | It needs no bundled runtime and fits the memory target. | Owner |
| 3 | Interface | Use strict TypeScript and React. | Contributors know React widely and the main editor and terminal libraries work with it. | Delegated |
| 4 | Shared types | Generate TypeScript types from the Rust definitions. | Manual copies would drift apart. | Delegated |
| 5 | Code editor | Use CodeMirror 6 for code and Markdown source. | It supports large files and loads features separately. | Delegated |
| 6 | Visual Markdown | Use CodeMirror 6 for visual editing as well, show formatting over the source and save each edit as a small source change. | [Trial 02](../../experiments/02-markdown/README.md) found that rewriting documents changes untouched text. | Delegated |
| 7 | Terminal | Use xterm.js with pseudo-terminals owned by the core. | A terminal must survive an interface restart. | Delegated |
| 8 | Database | Use SQLite and its full-text index. | It works offline without a database server. | Delegated |
| 9 | Git | Run the user's installed Git executable. | Existing configuration, hooks and credentials keep working. | Delegated |
| 10 | Secrets | Use the operating system credential store. | This applies [security decision 11](../product/guvenlik.md). | Delegated |
| 11 | Versions | Commit lock files and update dependencies in separate reviewed changes. | Builds stay repeatable and regressions traceable. | Delegated |
| 12 | Linux packages | Publish a Debian package and an AppImage first. | One integrates with Ubuntu and the other runs without installation. | Delegated |
| 13 | Fallback | Reconsider the shell if terminal, Markdown or rendering tests fail on WebKitGTK. | The web interface can largely move to another shell. | Delegated |
| 14 | Playground isolation | Run executable content in a separate web view with its own rules, processes and memory limit. | [Trial 05](../../experiments/05-playground/README.md) showed that a stuck page freezes the application when it shares its web view. | Delegated |

## Initial measurement

The same interface draft was opened on the development laptop on 2026-12-22. Memory is the proportional share across all processes. WebKitGTK used a small Python window. [Trial 01](../../experiments/01-shell/README.md) later measured Tauri and met the opening and memory targets.

| Measure | Electron 45.8.2 | WebKitGTK 2.52 |
|---|---|---|
| Idle memory | 268 to 287 MB | 208 to 214 MB |
| Memory with 2,000 messages | 302 to 318 MB | 243 to 249 MB |
| Median frame time while scrolling | 6.9 ms | 17 ms |
| Compressed runtime | 119 MB | Supplied by the system |

## Walking skeleton measurement

`tools/measure.py` ran the release package five times on the development laptop on 2026-12-22, on battery with the balanced power profile. Memory includes the window, the web engine and the core, without an AI tool.

| Measure | Target | Result |
|---|---|---|
| Opening until the page asks for its folder | 2 seconds | 0.67 to 0.78 seconds |
| Memory with one project open | 300 MB | 166 to 212 MB across two builds |
| Idle processor use | 1 percent of one core | 0.1 percent over one minute, after the first seconds |
| Package size | 100 MB | 3.8 MB |

The two shorter idle samples gave 1.0 and 1.7 percent, and their cause was not isolated. The opening figure ends just before the first content appears. It cannot be compared directly with trial 01, which ran in power saver mode. The memory difference between the two builds was not explained.

## Required validation

Measure scrolling again on mains power. Repeat the measurements with a long conversation in the product, a document, a terminal and a project index.
