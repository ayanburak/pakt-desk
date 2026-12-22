# Trial 01: Shell

## Question

Can a Tauri window hold a document, a long conversation and a terminal within the opening and memory targets?

## Result

Yes on the development laptop. It ran on battery in power saver mode, so these are slow conditions. The owner tried the window on the same day and accepted the writing comfort and scrolling.

| Measure | Target | Result |
|---|---|---|
| Opening to a usable window | 2 seconds | 1.82 to 1.93 seconds |
| Memory after opening | 300 MB | 233 to 242 MB |
| Memory with 10,000 messages, 200,000 terminal lines and a 256 KB document | None set | 313 MB |
| Package size | 100 MB | 2.1 MB, with the web engine supplied by the system |
| Page work for one typed letter in a 20 KB document | 50 ms | 11 ms median, 20 ms worst |
| Page work for one typed letter in a 256 KB document | 50 ms | 19 ms median, 38 ms worst |
| 200,000 terminal lines | No lost text | All arrived in order in 0.7 seconds |
| Time between frames while scrolling | None set | 28 ms |

Memory is the proportional share across all processes. The typing figures exclude the time the system needs to show the frame. The page has no React, provider session or project index, so the product will need more than these figures.

## Findings

- **Conversation:** Keeping all 10,000 messages in the page took 6.6 seconds to fill and then stalled scrolling, even with the browser's own option for skipping hidden content. Drawing only nearby groups reduced this to 22 ms. The text did not jump. After a jump to the end, one run showed an empty area for five steps.
- **Terminal:** Sending each small piece separately took 4.8 seconds. Collecting the output and sending larger pieces reduced this to 0.7 seconds. The page confirms what it has drawn, so a fast command cannot fill memory.
- **Editor:** Formatting is drawn over the Markdown source. In a Chromium check, typing, table cells and task boxes changed only their own lines, and undo restored the source exactly.
- **Table cells:** Select all inside a cell first selected the whole document, and typing then erased it. Cells now keep their keys to themselves. The product needs a test for this case.
- **Graphics:** Using the integrated GPU saved about 20 MB and made typing about 40 percent faster. Opening improved by about 0.1 seconds. The trial forced this through an environment variable that is specific to Mesa.

## Limits

- Frames arrived every 28 ms at a nearly constant rate. The cause was not found, and power saver mode may limit it. Repeat this on mains power.
- The opening has little room left. The product must open its window before loading the project and terminal.
- The editor's behavior was checked automatically in Chromium and by the owner in the Tauri window.
- Images, footnotes and mathematics are still shown as source.
- Other distributions were not tested.

## Running the trial

The system needs a C compiler, Rust and the WebKitGTK 4.1 development files.

```bash
cd experiments/01-shell
npm ci --ignore-scripts
npm run build
python3 trial.py        # measurements
python3 trial.py try    # open the window and try it
```
