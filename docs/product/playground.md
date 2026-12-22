# Playground

Status — **Approved**

## Principles

The Playground lets users inspect and try agent output inside a project. Apply the [product principles](vizyon.md) to resource use, user control and local storage. The [release scope](kapsam.md) defers freehand drawing.

## Decisions

| ID | Topic | Decision | Rationale |
|---|---|---|
| 1 | Experience | Present static content, interactive visualizations and isolated runnable prototypes. | Users can test a proposed design or simulation directly. |
| 2 | Formats | Target all content types listed below and load viewers on demand. | Unused viewers should consume few resources. |
| 3 | Agent access | Expose Playground operations through MCP and supported internal integrations. | Different providers can use the same project workspace. |
| 4 | Placement | Support movable panels, tabs, full screen and independent windows. | Users can arrange results across displays. |
| 5 | Presentation | Let users choose how new results appear. Default to a preview card in chat that opens on request. | Presenting a result should preserve the user's focus by default. |
| 6 | Organization | Support multiple named items and tabs per project. | Related diagrams, prototypes and reports can coexist. |
| 7 | Versions | Retain versions with configurable limits and support comparison and restoration. | Users can revisit earlier design iterations. |
| 8 | Comparison | Compare alternatives and versions side by side with synchronized scrolling. | Matching positions make differences easier to inspect. |
| 9 | Interaction | Support the viewing and prototype controls below. | Users need to explore behavior as well as appearance. |
| 10 | Feedback | Attach feedback to an entire item, a selected element or a region. | Users can point directly to what needs attention. |
| 11 | Source | Let users inspect, edit, copy, rerun, compare and send source for revision. | Users can refine a prototype directly. |
| 12 | Storage | Store items in local application data and export to the project folder on request. | Experiments should leave project files untouched by default. |
| 13 | Retention | Distinguish temporary and persistent items and allow configurable cleanup of temporary items. | One-off results need not accumulate indefinitely. |
| 14 | Isolation | Run executable content in isolation with the defaults below and require explicit permission for additional access. | Prototypes should stay separate from personal data and the host application. |
| 15 | Resources | Pause hidden content, support resource limits and provide a manual stop control. | Inactive simulations should not compete with foreground work. |
| 16 | Export | Offer the export formats below where compatible with the content. | Users can reuse results outside the application. |
| 17 | Context | Send a reference and brief description to chat and retrieve source on demand. | This reduces repeated inclusion of source in later turns while initial generation still consumes tokens. |

## Content and interaction

Support Markdown, HTML and CSS, JavaScript, SVG, Mermaid, JSON, tables, charts, mathematical expressions, images, Canvas, WebGL and PDF.

Agents can create, update, list, read, present and compare items and receive feedback. Users can choose automatic foreground presentation, the chat preview or a background update. The preview opens the associated item.

Provide zoom, pan, scrolling, full screen, text selection and copying, buttons, form input, simulation parameters, chart inspection, element selection and screenshots. Users can send feedback to the lead, [ask independently](baglam.md) or save a note.

## Execution defaults

| Capability | Default |
|---|---|
| Network, local filesystem, project files, terminal, account information and internal application data | No access |
| Clipboard | Requires user action |
| Persistent storage | Restricted |

## Export

Offer PNG, SVG, PDF, HTML, Markdown, JSON, CSV and a ZIP archive of source files according to content type.
