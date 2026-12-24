/**
 * file: ui/features/decision/view.tsx
 * importable: yes
 *
 * description: Proposed decisions beside the words of the user, and the decisions in force.
 */

import { useState } from "react";
import type { Ruling, Verdict } from "../../shared/contract";
import { Markdown } from "../../shared/markdown";
import { text } from "../../shared/text";
import type { Wording } from "./decisions";

type Actions = {
  onSettle: (decision: string, verdict: Verdict) => Promise<void>;
  /** Opens the document that holds a decision. */
  onOpen: (path: string) => void;
  /** Opens the conversation a decision comes from. */
  onSource: (session: string) => void;
};

type Props = Actions & {
  list: Ruling[];
  edits: Record<string, Wording>;
  onEdit: (id: string, wording: Wording) => void;
};

/** Shows what waits for an answer first. */
export function DecisionsView({ list, edits, onEdit, ...actions }: Props) {
  const of = (...states: Ruling["state"][]) => list.filter((ruling) => states.includes(ruling.state));
  const [open, active, past] = [of("proposed"), of("active"), of("rejected", "superseded")];
  return (
    <section className="decisions" aria-label={text("decisions.title")}>
      {list.length === 0 && <p className="soft">{text("decisions.empty")}</p>}
      {open.length > 0 && <h2>{text("decisions.proposed")}</h2>}
      {open.map((ruling) => (
        <Review
          key={ruling.id}
          ruling={ruling}
          old={list.find((other) => other.id === ruling.replaces)}
          wording={edits[ruling.id] ?? ruling}
          onEdit={(wording) => onEdit(ruling.id, wording)}
          {...actions}
        />
      ))}
      {active.length > 0 && <h2>{text("decisions.active")}</h2>}
      {active.map((ruling) => (
        <Settled key={ruling.id} ruling={ruling} {...actions} />
      ))}
      {past.length > 0 && (
        <details>
          <summary>{text("decisions.past", { count: String(past.length) })}</summary>
          {past.map((ruling) => (
            <Settled key={ruling.id} ruling={ruling} {...actions} />
          ))}
        </details>
      )}
    </section>
  );
}

type ReviewProps = Actions & { ruling: Ruling; old?: Ruling; wording: Wording; onEdit: (wording: Wording) => void };

// The words of the user stay in sight while the text is changed, so a shift in meaning shows.
function Review({ ruling, old, wording, onEdit, onSettle, onOpen, onSource }: ReviewProps) {
  const [sending, setSending] = useState(false);
  const { title, wording: body, document } = wording;
  const change = (part: Partial<Wording>) => onEdit({ title, wording: body, document, ...part });
  const send = async (verdict: Verdict) => {
    setSending(true);
    await onSettle(ruling.id, verdict);
    setSending(false);
  };
  return (
    <form
      className="review"
      aria-label={ruling.title}
      onSubmit={(event) => {
        event.preventDefault();
        void send({ is: "approve", title, wording: body, document });
      }}
    >
      <div className="said">
        {ruling.question && (
          <details>
            <summary>{text("decisions.question")}</summary>
            <Markdown text={ruling.question} />
          </details>
        )}
        <small>{text("decisions.response")}</small>
        <blockquote>{ruling.response}</blockquote>
        {ruling.reason && (
          <>
            <small>{text("decisions.reason")}</small>
            <p>{ruling.reason}</p>
          </>
        )}
        <button type="button" className="link" onClick={() => onSource(ruling.session)}>
          {text("decisions.source")}
        </button>
      </div>
      <div className="proposed">
        <label>
          <small>{text("decisions.heading")}</small>
          <input type="text" value={title} onChange={(event) => change({ title: event.target.value })} />
        </label>
        <label>
          <small>{text("decisions.wording")}</small>
          <textarea rows={5} value={body} onChange={(event) => change({ wording: event.target.value })} />
        </label>
        {old ? (
          <>
            <small>{text("decisions.replaces")}</small>
            <blockquote>{old.wording}</blockquote>
          </>
        ) : (
          <label>
            <small>{text("decisions.document")}</small>
            <input type="text" value={document} onChange={(event) => change({ document: event.target.value })} />
          </label>
        )}
        <div className="row">
          <button type="submit" className="primary" disabled={sending || !title.trim() || !body.trim()}>
            {text(old ? "decisions.replace" : "decisions.approve")}
          </button>
          <button type="button" disabled={sending} onClick={() => void send({ is: "reject" })}>
            {text("decisions.reject")}
          </button>
          {old && (
            <button type="button" className="link" onClick={() => onOpen(old.document)}>
              {old.document}
            </button>
          )}
        </div>
      </div>
    </form>
  );
}

function Settled({ ruling, onOpen, onSource }: Actions & { ruling: Ruling }) {
  return (
    <article className="settled">
      <h3>{ruling.title}</h3>
      <Markdown text={ruling.wording} />
      {!ruling.intact && <p className="problem">{text("decisions.changed")}</p>}
      <details>
        <summary>{text("decisions.origin")}</summary>
        <small>{text("decisions.response")}</small>
        <blockquote>{ruling.response}</blockquote>
        {ruling.reason && <p>{ruling.reason}</p>}
      </details>
      <div className="row">
        {ruling.state !== "active" && <small>{text(`decisions.${ruling.state as "rejected" | "superseded"}`)}</small>}
        {ruling.state === "active" && (
          <button type="button" className="link" onClick={() => onOpen(ruling.document)}>
            {ruling.document}
          </button>
        )}
        <button type="button" className="link" onClick={() => onSource(ruling.session)}>
          {text("decisions.source")}
        </button>
      </div>
    </article>
  );
}
