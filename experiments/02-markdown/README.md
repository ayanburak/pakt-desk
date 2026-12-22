# Trial 02: Markdown

## Question

A small visual edit should change only the text it concerns. Rewriting the rest of a document creates false changes in Git and hides what an agent or user really edited. This trial compares three ways of saving an edit.

## Result

The Markdown source must remain the authority and every visual edit must become a small source change. In 2,541 generated edits, this method always produced the intended document and left every other line untouched.

| Saving method | Result |
|---|---|
| Write the whole document again | 124 of 125 files changed without any edit |
| Write the edited block again | The rest stayed intact, but up to 12.8 lines changed on average for one edit |
| Change only the affected source text | One line changed per edit, or three when splitting a paragraph |

## Method

The set contained 123 of the project owner's documents with 26,417 lines in total, including two versions of a difficult sample. The sample covers front matter, mixed list markers, nested lists, tables, tasks, footnotes, mathematics, HTML and both line ending styles. Files were only read and edits happened in memory.

Nine edits were tested: typing a word, typing special characters, deleting a word, bold text, heading level, task state, new list item, new table row and splitting a paragraph. After each edit, the resulting source was parsed again and compared with the intended document structure.

## Findings

Rewriting with remark preserved the meaning of 124 files but changed their formatting. The default prosemirror-markdown setup changed the meaning of 121 files because it does not include tables, front matter and other extensions. A custom setup could preserve more, but would still rewrite the document.

Parsing the largest file of 256 KB took about one second after warming up, while a 21 KB file took 20 milliseconds. The editor must update its structure incrementally and cannot parse the whole document after every key press.

## Decision

Use CodeMirror 6 for both source and visual editing. The visual view decorates the source, which stays unchanged beneath it. This also avoids loading a second editor.

## Limits

The edits came from the document structure and not from a person using an editor. Cursor movement, selection, table editing and writing comfort need an interactive prototype. Pasting formatted content, moving blocks and editing nested tables or lists were not tested.

## Running the trial

The set used here is private, so another run will give different counts. The built-in sample is always included.

```bash
cd experiments/02-markdown
npm ci --ignore-scripts
node trial.mjs ../../docs
```
