# Pakt Desk

An AI workspace for documents and projects. The package is called `pakt-desk`, while the command, the data folders and the code use the short name `desk`.

The application is at an early stage. A folder can be opened and trusted, and its documents, code and images open as tabs. Markdown is edited as formatted text or source, code with highlighting. Codex, Claude Code or Antigravity can work on the project in a conversation beside the text, and selected text can be sent to that conversation or to a side question it never sees. Changed files, comparisons and the history of a Git repository are shown and never changed. When the window closes during work, that work can be stopped or continued in the background. Several accounts of the same tool can be used, with their limits in view. When an account is used up, the work can wait for its limit or move to another account. An agent can propose project decisions, which are written into a document once you approve them, and it can ask to start helpers on your other accounts. The instructions, skills, hooks and MCP servers of every account are shown in one place, where they can be changed and brought back, and the tools themselves can be installed and updated. A terminal and commits follow in later milestones. The plan is in the [roadmap](docs/production/yol-haritasi.md) and the design in the [documentation](docs/README.md).

## Requirements

The application runs on Linux. Building it needs stable Rust, Node.js 24, a C compiler and the WebKitGTK 4.1 development files. On Ubuntu the last two come from these packages.

```bash
sudo apt install build-essential libwebkit2gtk-4.1-dev librsvg2-dev
```

At least one of the three tools has to be installed and signed in. The application starts the installed program and never reads its credentials. The Git view needs Git.

## Running

The interface libraries are installed once. After that, one command builds the application and opens its window, where a folder is chosen. The first build takes several minutes and later ones a few seconds.

```bash
npm ci --ignore-scripts
npm run app
```

The running window ignores changes to its own source code until the command is started again. `npm run app:dev` opens a window that follows every change instead. It reloads or restarts when a source file is saved and then returns to the folder choice, so it is unsuitable for working on this repository inside the application.

`npm run package` builds a Debian package below `target/release/bundle/deb`.

## Checks

One script runs the same checks as the build server. The tests use temporary folders and stand-ins for the AI tools, so they need no account and leave the installed tools alone.

```bash
python3 tools/check.py
```

`python3 tools/measure.py` opens the packaged window several times and measures opening time and memory. With `document` after it, the script builds a copy that opens and edits a document by itself and measures that instead.

## Stored data

Conversations and the files of the web engine are kept below `~/.local/share/desk` and logs below `~/.local/state/desk`. The output of long jobs is kept there in the folder `jobs` and removed thirty days after a job has ended. The answers themselves stay in the history of the tool that gave them. Unsaved text is kept there as well until it is saved. Deleting these folders removes everything the application has stored.

## License

[Mozilla Public License 2.0](LICENSE)
