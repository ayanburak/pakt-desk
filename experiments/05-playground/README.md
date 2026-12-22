# Trial 05: Playground

## Question

Can a page written by an agent run its own code without reaching the network, files, the application or its data?

## Result

Yes, in a second web view with its own processes. None of its attempts reached the test listener, and a stuck page could be stopped without affecting the application. A restricted frame inside the application page also blocked the network, but a stuck page froze the whole application.

| Check | No protection | Restricted frame | Separate view |
|---|---|---|---|
| Kinds of network attempt that arrived | 21 | 0 | 0 |
| Read a private file, application page or stored data | No | No | No |
| Reached the application's message handler | No | Yes, but the call was rejected | No |
| Longest application pause while a page was stuck | 52 ms after a forced stop | 4,010 ms | 52 ms after a forced stop |
| Page over the 300 MB memory limit | Not tested | No separate limit | Stopped, and the next page opened |
| Hidden page | Slowed by the engine | Kept running | Stopped drawing, one timer call per second |
| Page process could see a file outside the application's folders | Yes | Yes | No |
| Own code, canvas, WebGL and worker | Worked | Worked | Worked |

The attempts covered scripts, images, fonts, frames, forms, links, downloads, page changes, workers and WebSocket. The listener counted arrivals, so the result does not depend on what the page claimed.

## Findings

- **Layers:** The separate view uses page rules, refused navigation, an unusable proxy and the engine's process sandbox. With the page rules removed, the other layers still blocked every network attempt. Storage inside the view then worked, but it disappears with the view.
- **Tauri:** Tauri treats every address scheme registered with it as part of the application. Playground content must use a scheme registered only with its own view.
- **Application folders:** The engine lets its sandboxed process see the application's own data folders. Pages could not read them, but a defect in the engine might expose them.
- **Memory:** The limit reacts after the fact. The page had reached 495 MB when it was stopped.
- **Placement:** The view appeared at the requested position inside the window. It always lies above the application page, so menus and dialogs need the view to be hidden or moved.

## Decision

Run executable Playground content in a separate web view with all four layers. Do not register its scheme with Tauri. Offer one narrow message channel for feedback and treat its messages as untrusted.

## Limits

- WebRTC did not reach the listener even without protection, so its blocking is unproven. The view also disables it.
- DNS requests were not recorded. The view disables early lookups.
- Clipboard and location were refused in every mode, so the trial does not show which layer refused them.
- Without protection, the camera attempt opened a system permission dialog on the desktop. The restricted frame and the separate view refused it without a dialog. The attempt was then removed from the trial, because the answer is stored for all applications outside a sandbox.
- Defects in the web engine and graphics driver were not tested. System updates remain the protection against known ones.
- Only WebKitGTK 2.52 on Ubuntu was tested. The process sandbox depends on the system allowing it.

## Running the trial

```bash
cd experiments/05-playground/src-tauri
cargo build
cd ..
python3 trial.py
```
