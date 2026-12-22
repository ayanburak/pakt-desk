# Workspace

An AI workspace for documents and projects. It has no name yet, so the folders and the package use the placeholder `workspace-dev`.

The application is at an early stage. A folder can be opened and trusted, its Markdown documents can be read and edited, and Codex can work on them in a conversation beside the text. Selected text can be sent to that conversation or to a side question it never sees. Work continues when the window closes. Tabs, code files and further AI tools follow in later milestones. The plan is in the [roadmap](docs/production/yol-haritasi.md) and the design in the [documentation](docs/README.md).

## Requirements

The application runs on Linux. Building it needs stable Rust, Node.js 24, a C compiler and the WebKitGTK 4.1 development files. On Ubuntu the last two come from these packages.

```bash
sudo apt install build-essential libwebkit2gtk-4.1-dev librsvg2-dev
```

Codex has to be installed and signed in. The application starts that installed program and never reads its credentials.

## Running

The interface libraries are installed once. After that, one command builds the core and opens the window. A folder can also be chosen inside the window.

```bash
npm ci --ignore-scripts
npm run app
```

`npm run package` builds a Debian package below `target/release/bundle/deb`.

## Checks

One script runs the same checks as the build server. The tests use temporary folders and a stand-in for Codex, so they need no account and leave the installed tools alone.

```bash
python3 tools/check.py
```

`python3 tools/measure.py` opens the packaged window several times and measures opening time and memory.

## Stored data

Conversations and the files of the web engine are kept below `~/.local/share/workspace-dev` and logs below `~/.local/state/workspace-dev`. The answers themselves stay in the history of Codex. Unsaved text is kept there as well until it is saved. Deleting these folders removes everything the application has stored.

## License

[Mozilla Public License 2.0](LICENSE)
