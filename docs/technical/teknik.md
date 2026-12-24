# Technical foundation

Status — **Approved**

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
| 11 | Versions | Commit lock files, pin interface libraries to exact versions and update dependencies in separate reviewed changes. | Builds stay repeatable and regressions traceable. | Delegated |
| 12 | Linux packages | Publish a Debian package and an AppImage first. | One integrates with Ubuntu and the other runs without installation. | Delegated |
| 13 | Fallback | Reconsider the shell if terminal, Markdown or rendering tests fail on WebKitGTK. | The web interface can largely move to another shell. | Delegated |
| 14 | Playground isolation | Run executable content in a separate web view with its own rules, processes and memory limit. | [Trial 05](../../experiments/05-playground/README.md) showed that a stuck page freezes the application when it shares its web view. | Delegated |
| 15 | Drawing | Draw the window without the graphics card and load only the driver of the card that owns the screen. | An open document otherwise exceeds the memory target, and scrolling is equally smooth. | Delegated |
| 16 | Code languages | Load the highlighting of a language only when a file needs it. | The window should not pay for languages that are never opened. | Delegated |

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
| Memory at the trust question | 300 MB with one project open | 166 to 212 MB across two builds |
| Idle processor use | 1 percent of one core | 0.1 percent over one minute, after the first seconds |
| Package size | 100 MB | 3.8 MB |

The two shorter idle samples gave 1.0 and 1.7 percent, and their cause was not isolated. The opening figure ends just before the first content appears. It cannot be compared directly with trial 01, which ran in power saver mode. The memory difference between the two builds was not explained.

## Vertical slice measurement

Measured on 2026-12-22 in headless Chromium against the real core, on the development laptop.

| Measure | Target | Result |
|---|---|---|
| List of a project with 10,000 files, 2,501 of them documents | 1 second | 0.3 seconds until the list is visible |
| Slowest key while typing in a 256 KB document with about 3,000 tables | 50 ms | 48 ms at a normal typing speed, 32 ms median |
| Open that document | None set | 0.8 seconds |

`tools/measure.py` ran the package five times in the Tauri window. It opened in 0.80 to 1.40 seconds and used 245 to 247 MB, with 0.03 percent idle processor use and a package of 5.0 MB. These memory figures, like those of the walking skeleton, were taken at the trust question, before a document and its editor are loaded.

CodeMirror view 6.44.4 stops responding when text is typed directly above a table. The project stays on 6.44.3 until a later version passes the test for this case.

## Open document measurement

Measured on 2026-12-22 in the Tauri window on the development laptop, once per document, with the balanced power profile. A script typed 66 letters, so keyboard and display delay are not included.

| Measure | Target | 5 KB document | 256 KB document |
|---|---|---|---|
| Memory with the project open | 300 MB | 276 MB | 278 MB |
| Memory with the document open | 300 MB | 304 MB | 338 MB |
| Memory after typing | 300 MB | 314 MB | 349 MB |
| Open the document | None set | 0.40 seconds | 0.40 seconds |
| Slowest key | 50 ms | 25 ms | 34 ms |

An open document exceeded the memory target. The next section describes the cause and the result.

## First alpha measurement

Measured on 2026-12-22 in the Tauri window on the development laptop, on mains power with the balanced profile. `tools/measure.py document` opens, scrolls and edits each document once.

| Measure | Target | 5 KB | 256 KB of prose | 256 KB with about 1,700 tables |
|---|---|---|---|---|
| Memory with the document open | 300 MB | 250 MB | 285 MB | 279 MB |
| Memory after typing | 300 MB | 250 MB | 285 MB | 278 MB |
| Open the document | None set | 0.37 seconds | 0.39 seconds | 0.39 seconds |
| Slowest key | 50 ms | 17 ms | 27 ms | 25 ms |
| Median time between frames while scrolling | None set | 8 ms | 8 ms | 8 ms |

Two causes were found. The laptop has two graphics cards, and the window loaded the drivers of both although only one draws the screen. Drawing through the graphics card also kept a second copy of the page. The window now leaves out the unused driver and draws without the card. Turning off the optimizing compiler of the script engine saved memory as well but doubled the time of a key, so it stays on.

The figures move by about 20 MB between runs because the engine frees memory at its own time. A document whose whole 256 KB lie in a single line used 301 to 311 MB and needed up to 148 ms for a key. This case stays open. Machines with one graphics card or another driver were not measured.

`tools/measure.py` ran the package five times. It opened in 0.42 to 0.47 seconds and used 202 to 203 MB at the trust question, with 0.12 percent idle processor use and a package of 5.6 MB. In headless Chromium against the real core, a project with 10,000 files was listed after 0.46 seconds, a change between two tabs took 68 ms in the median and 83 ms at the 95th percentile, and the Git view with 10,000 new files appeared after 0.93 seconds.

## Continuity measurement

`tools/measure.py` ran the M4 package five times on 2026-12-23. It opened in 0.42 to 0.53 seconds and used 202 to 203 MB at the trust question, with 0.02 percent idle processor use and a package of 6.0 MB. An earlier run on the same date had shown 159 MB. The version before M4 was therefore built again and both windows were measured in turn, four times each. It used 198 MB and M4 used 201 to 202 MB, so M4 itself adds about 4 MB. The rest comes from the state of the computer. The memory is counted as a share, so one likely cause is another program that uses the same web engine, which was not checked.

## Coordination measurement

`tools/measure.py` ran the M5 package five times on 2026-12-24. It opened in 0.41 to 0.99 seconds, with a median of 0.44 seconds, and used 166 to 169 MB at the trust question, with 0.28 percent idle processor use and a package of 6.1 MB. The lower memory is no proven improvement, because earlier versions moved by a similar amount with the state of the computer and were not measured again beside it.

## Setup measurement

`tools/measure.py` ran the M6 package five times on 2026-12-24. It opened in 0.41 to 0.86 seconds, with a median of 0.43 seconds, and used 168 to 170 MB at the trust question, with 0.02 percent idle processor use and a package of 6.3 MB. Listing the setup of six real accounts took 0.24 seconds in a development build.

## Required validation

Repeat the measurements with a long conversation in the product, a terminal and a project index.
