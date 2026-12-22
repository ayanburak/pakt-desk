# Interface layout and interaction

Status — **Approved**

## Principles

Apply [order and control](../product/vizyon.md) to the main window. The document and the lead agent stay visible together. See the [design language](tasarim.md) for appearance. The [interactive draft](taslak.html) opens with the layout and appearance the owner selected. Its content is invented, the rejected alternatives remain available in it, and opening it loads fonts from Google.

## Decisions

| ID | Topic | Decision | Rationale | Basis |
|---|---|---|---|---|
| 1 | Default layout | Place project navigation on the left, documents in the center and the lead conversation on the right. | Users can read and direct an agent without switching views. | Owner |
| 2 | Panels | Let users resize, hide and move panels. | Different tasks need different amounts of space. | Delegated |
| 3 | Saved layouts | Save named layouts and remember the last layout per project. | Users should not rebuild their workspace each time. | Delegated |
| 4 | Navigation | Group the sidebar into work, documents, sessions and Playground items, and hide empty groups. | Users see only what the project contains. | Delegated |
| 5 | Central area | Open documents, code, decisions, tasks, Git and Playground items as tabs in the central area. | One place for content prevents competing windows. | Delegated |
| 6 | Messages | Show user messages as compact bubbles aligned to the right and agent responses as bubbles across the conversation width. | Speakers stay distinct while long technical responses keep enough space. | Owner |
| 7 | Wide content | Scroll wide tables and code inside the bubble and offer to open them in the central area. | A narrow conversation panel must not make output unreadable. | Delegated |
| 8 | Entry field | Keep [search and commands](../product/arama-ve-gecmis.md) at the top of the window. | Users can reach any feature without a permanent button. | Delegated |
| 9 | Selection | Show relevant actions beside selected text and dismiss them without changing the selection. | Actions stay close without crowding the page. | Delegated |
| 10 | Side questions | Open [independent questions](../product/baglam.md) beside the selected content and state that the lead context is unaffected. | Users can ask freely without wondering where the message goes. | Delegated |
| 11 | Interruptions | Use blocking dialogs only when work cannot safely continue without an answer. | Agent activity should not take focus while the user types. | Delegated |
| 12 | Narrow windows | Collapse navigation first and then the conversation, with a control to reopen each. | The active document remains readable. | Delegated |
| 13 | Empty and failed states | Explain what happened and offer the next useful action. | A blank panel gives users no way forward. | Delegated |

A bubble change requires no change to stored conversations. Presentation remains separate from [session records](../product/sohbet.md).
