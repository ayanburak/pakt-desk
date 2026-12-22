# Decision management and user approval

Status — **Approved**

## Principles

Apply [control and order](vizyon.md) to project decisions. Keep the user's words distinct from agent interpretations. Use [document review](belge-sistemi.md) to inspect the proposed wording in context.

## Decisions

| ID | Topic | Decision | Rationale |
|---|---|---|---|
| 1 | Authority | Only explicit user approval makes a decision binding. | An agent's inference cannot establish user intent. |
| 2 | Record | Support the record fields below, including links to earlier versions. | Users need to trace current decisions back to their sources. |
| 3 | Types | Distinguish permanent, temporary, conditional, preference, prohibition and deferred decisions. | A temporary choice must retain its limits. |
| 4 | Lifecycle | Apply the review and validity states below. | Users need to know which decisions apply now. |
| 5 | Review | Display the original response beside the proposed wording, type, scope, target document and source link. | Users can spot a change in meaning before approval. |
| 6 | Batch review | Allow individual edits and batch approval of selected items only. | Users can approve a subset without accepting the rest. |
| 7 | Short replies | Limit brief consent to the last explicitly presented decision or numbered group. | Consent cannot expand to additional actions. |
| 8 | Conflicting input | Show any conflict between the selected option and the explanation and ask before finalizing. | Guessing can turn an ambiguous answer into a false rule. |
| 9 | Storage | Keep the authoritative wording in Markdown and supporting references, approvals and decision history in local application data. | Other tools can read the current decision without a second active copy. |
| 10 | Replacement | Preserve the previous decision and record the reason for the change. When the user approves the replacement, mark the previous decision as superseded and activate the new one. | Users can trace why a decision changed without treating an earlier version as current. |
| 11 | Anchors | Link decisions to paragraphs and sections in the interface without requiring Markdown markers. | Readers can trace a statement directly from its location. |
| 12 | Citations | Request verifiable decision references when an agent invokes a prior decision and flag unsupported claims. | Users can check the evidence behind an agent's response. |
| 13 | Objections | Allow challenges, suspension, correction and review of affected documents. | A disputed interpretation should be easy to investigate. |
| 14 | External edits | Flag wording that differs from the approved text and require renewed review without overwriting the edit. | Approval covers the specific wording the user reviewed. |
| 15 | Decision center | Provide searchable, sortable and filterable views of current and historical records with document navigation. | Large projects need a single place to inspect decisions. |
| 16 | Agent context | Prioritize critical and task-relevant decisions and make other applicable decisions available on demand. | Agents can work within the [context budget](baglam.md). |
| 17 | Portability | Allow selective export and import of decision history, source references and approval records. | Users can move records without automatically publishing private conversations. |

## Record and review

Support a decision ID, title, category, original question, options, exact user response, agent interpretation, approved wording, stated rationale, source conversation, related documents, proposing agent, approval time, status and scope. Never invent a rationale on the user's behalf.

Submit proposals for review. Users can reject, defer, request changes, edit or approve. Approved decisions can be suspended, revoked, expire or undergo replacement. Users can open the original exchange, flag a misinterpretation, initiate review, propose a correction and inspect affected documents.

## Replacement

Keep the current decision in force during review. Present the proposed wording, the reason for the change, affected documents and related tasks. On approval, link the versions and preserve the previous wording, source conversation and approval record in history. Only the new version governs future work.

## Decision center

Expose pending, active, temporary, deferred, potentially conflicting, disputed, unverified, superseded, revoked and historical decisions. Clearly label superseded versions in search results and when citing history.
