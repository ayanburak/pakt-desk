# Documents and Markdown editing

Status — **Approved**

## Principles

The [product principles](vizyon.md) apply to document ownership, review and context use. Documents follow the [file editor rules](dosya-yonetimi.md) for saving, external changes, local history and access. See [release scope](kapsam.md) for delivery stages.

## Decisions

| ID | Topic | Decision | Rationale |
|---|---|---|---|
| 1 | Views | Offer reading, visual editing, Markdown source and a split source view with live preview. | Each task benefits from a different balance of readability and control. |
| 2 | Source of truth | Keep the Markdown file on disk authoritative and preserve untouched source formatting during visual edits. | Documents remain usable outside the application without unrelated changes. |
| 3 | Syntax | Support the Markdown features listed below, with optional wiki links. | Technical documents often combine text, code, formulas and diagrams. |
| 4 | Visual editing | Provide inline formatting and block editing tools. | Users can edit structured documents directly. |
| 5 | Explorer | Add a document explorer alongside the file explorer, both pointing to the same files. | Readers can browse documents without other project files obscuring them. |
| 6 | Navigation | Support heading navigation, folding, search, bookmarks and reading position restoration. | Readers can return to specific passages in long documents. |
| 7 | Relationships | Include standard links, backlinks, broken link detection and a visual document graph. | Readers can trace relationships across large collections. |
| 8 | Selection | Offer the selection actions below and use independent context for auxiliary questions unless explicitly sent to the lead. | Asking for help should preserve the lead conversation. |
| 9 | Discussions | Attach independent conversations to documents and selected passages. | Readers can revisit a discussion where it originated. |
| 10 | Agent edits | Let users choose an editing policy by project, folder or document. | Critical decisions may need closer review than routine work. |
| 11 | Review | Provide both source and rendered comparisons with full or partial review. | Users can evaluate and accept changes individually. |
| 12 | History | Extend file history with available provenance and section restoration. | Users can trace how a statement entered a document. |
| 13 | Annotations | Store personal annotations in local application data and keep them out of automatic AI context. | Private notes stay outside shared Markdown files and Git. |
| 14 | Reading | Make all reading controls below customizable. | Readers can adjust the layout for long sessions. |
| 15 | Attachments | Let users choose a destination folder for images and attachments per project. | Projects can follow their own storage conventions. |
| 16 | Health | Combine local checks with independent AI analysis started explicitly by the user. | Users control context use and provider costs. |

## Reading and editing

Support headings, paragraphs, bold, italic, strikethrough, ordered and unordered lists, task lists, tables, code blocks, quotations, links, images, footnotes, mathematical expressions, Mermaid diagrams, callouts and YAML front matter.

Show formatting tools on selection and offer slash commands for inserting content. Users can change heading levels, drag blocks, create and indent lists, edit tables visually, insert code blocks and choose their language, paste images, insert links, undo and redo.

Generate a clickable table of contents from headings. Let readers collapse and expand sections, copy heading links, navigate backward and forward, step through search matches and return to saved positions or bookmarks.

Reading controls include typeface, font size, line height, paragraph spacing, content width, light and dark themes, distraction-free reading, full screen and highlighting the focused paragraph.

## Conversations and change review

Selection actions include explanation, independent questions, sending to the lead or another agent, rewriting suggestions, consistency checks, related decisions, source research, Playground visualization, summaries and translation. Open a passage's discussion from its inline marker.

Editing policies include direct editing, prior approval and read-only access. The ability to enforce a policy across external CLI tools requires provider-specific validation.

Show additions, removals and replacements in both comparison views. Users can accept or reject the entire proposal or individual sections, edit before acceptance, request a revision and inspect the rationale.

Where available, show the timestamp, author or agent, conversation, task, rationale and approval status. Allow comparison with earlier versions and recovery of a selected section.

## Personal data and document health

Local annotations include highlights, personal notes, bookmarks, review flags and question markers.

| Check | Method |
|---|---|
| Broken links, missing files, invalid heading targets and documents without incoming links | Local analysis |
| Repeated information | Local analysis and optional AI review |
| Semantic contradictions and inconsistencies with decisions | User-initiated independent AI review |

Present AI findings as possibilities for the user to verify. A finding alone never establishes an error.
