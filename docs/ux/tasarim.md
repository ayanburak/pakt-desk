# Visual identity and design language

Status — **Approved**

## Principles

Reading comes first. Colour carries meaning, spacing separates content and controls appear when they are useful. The [product principles](../product/vizyon.md) decide whether an element belongs on screen.

## Decisions

| ID | Topic | Decision | Rationale | Basis |
|---|---|---|---|---|
| 1 | Direction | Use the plain, rounded style selected in the interface trial, with yellow as the marking colour. | The project owner preferred it after comparing three working directions. | Owner |
| 2 | Themes | Provide light and dark themes and follow the operating system by default. | Both themes are required and users already have a system preference. | Owner |
| 3 | Colour roles | Use the colour roles below instead of literal colours in components. | A shared role keeps both themes consistent. | Delegated |
| 4 | Yellow | Reserve yellow for selection, marked passages and the user's messages, and for primary actions in the dark theme. | Yellow loses its meaning when used as decoration. | Delegated |
| 5 | Status | Pair every status colour with text or a distinct shape. | Some users cannot distinguish the colours. | Delegated |
| 6 | Typeface | Use Schibsted Grotesk for the interface and documents, and IBM Plex Mono for code, within the reader's typeface settings. | Two typefaces keep the interface consistent and the package small. | Delegated |
| 7 | Font delivery | Include fonts in the application. | Opening the application must not contact a font server. | Delegated |
| 8 | Labels | Prefer words to icons and give every icon-only control a visible tooltip and an accessible name. | Unexplained icons force users to guess. | Delegated |
| 9 | Surfaces | Separate areas with thin lines and spacing, and reserve shadows for temporary windows. | Nested boxes compete with the content. | Delegated |
| 10 | Motion | Use short transitions only to explain a change of position or state. | Decorative motion distracts from reading and consumes resources. | Delegated |

## Colour roles

| Role | Light | Dark |
|---|---|---|
| Background | `#ffffff` | `#1b1b1d` |
| Text | `#1b1b1d` | `#ececee` |
| Secondary text | `#6c6c72` | `#9b9ba3` |
| Divider | `#ececee` | `#303034` |
| Primary action | `#1b1b1d` | `#ffe45c` |
| Text on primary action | `#ffffff` | `#1b1b1d` |
| Selected item | `#ffe45c` | `#4b4415` |
| Marked text and user message | `#fff0a0` | `#5c5317` |
| Text and number in code | `#8a5a00` | `#e3c078` |
| Added line | `#1f7a3d` | `#7fd19a` |
| Removed line | `#b3261e` | `#f2a19a` |

The last three were added with code files and the Git view and are delegated decisions. Code shows keywords in bold and comments in the secondary colour. Added and removed lines also carry a plus or minus sign.

## Shape and type

Use a 12 pixel corner radius for controls, messages and temporary windows. Start document text at 17 pixels with a line height of 1.68 and a maximum width of 680 pixels. Interface text starts at 14 pixels. [Reading controls](../product/belge-sistemi.md) can change these values.
