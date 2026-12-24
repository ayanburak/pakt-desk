/**
 * file: ui/features/session/conversation.tsx
 * importable: yes
 *
 * description: One session with its messages, its leftover commands and the message field.
 */

import { type KeyboardEvent, useCallback, useState } from "react";
import type { Fill, Request, Session } from "../../shared/contract";
import { language, text } from "../../shared/text";
import { Continuity } from "./continuity";
import { OpenSession, StopJob } from "./entry";
import { Messages } from "./messages";
import type { Model } from "./model";
import { Passage, type Quote, withQuote } from "./quote";

type Act = (request: Request) => Promise<boolean>;

type Props = {
  model: Model;
  act: Act;
  /** The session as it is listed. Without it the account stays as it is. */
  about?: Session;
  /** A chosen passage that travels with the next message. */
  quote?: Quote | null;
  onQuoteUsed?: () => void;
  /** Shows another session, such as a helper of this one. */
  onOpen?: (session: string) => void;
};

const ignore = () => {};

/** Shows a session and lets the user talk to it. */
export function Conversation({ model, act, about, quote = null, onQuoteUsed = ignore, onOpen = ignore }: Props) {
  const { session, state, tools, leftovers } = model;
  const onAnswer = useCallback(
    (entry: string, accept: boolean) => void act({ method: "answer", session, entry, accept }),
    [act, session],
  );
  const onStopJob = useCallback((job: string) => void act({ method: "stop_job", session, job }), [act, session]);
  return (
    <section className="conversation">
      <StopJob value={onStopJob}>
        <OpenSession value={onOpen}>
          <Messages entries={model.entries} onAnswer={onAnswer} />
        </OpenSession>
      </StopJob>
      {leftovers.length > 0 && (
        <section className="request" aria-label={text("leftovers.title")} role="alert">
          <strong>{text("leftovers.title")}</strong>
          <p>{text("leftovers.text")}</p>
          {leftovers.map((left) => (
            <pre key={left.pid}>{left.command}</pre>
          ))}
          <button type="button" className="primary" onClick={() => void act({ method: "terminate", session })}>
            {text("leftovers.end")}
          </button>
        </section>
      )}
      <footer>
        <div className="status" role="status">
          <span className={`state ${state}`}>{text(`state.${state}`)}</span>
          {about && <Filled fill={model.fill} />}
          {tools.map((tool) => (
            <span key={tool.name}>{text(tool.failed ? "tool.failed" : "tool.starting", { name: tool.name })}</span>
          ))}
        </div>
        {about && <Continuity session={about} state={state} act={act} />}
        {state === "failed" ? (
          <button type="button" className="primary" onClick={() => void act({ method: "retry", session })}>
            {text("chat.retry")}
          </button>
        ) : (
          <Composer key={session} model={model} act={act} quote={quote} onQuoteUsed={onQuoteUsed} />
        )}
      </footer>
    </section>
  );
}

// The tool measures this itself. Nothing is guessed when it says nothing.
function Filled({ fill }: { fill: Fill | null }) {
  if (!fill) return <span title={text("context.help")}>{text("context.unknown")}</span>;
  const number = (value: number) => value.toLocaleString(language);
  const exact = text("context.exact", { used: number(fill.used), size: number(fill.size) });
  return (
    <span title={`${exact} ${text("context.help")}`}>
      {text("context.filled", { percent: String(Math.round((100 * fill.used) / fill.size)) })}
    </span>
  );
}

// The text stays in the field until the core has stored it.
function Composer({ model: { session, state }, act, quote, onQuoteUsed }: Required<Omit<Props, "about" | "onOpen">>) {
  const [draft, setDraft] = useState("");
  const [stopping, setStopping] = useState(false);
  const free = state === "ready" || state === "interrupted" || state === "awaiting_quota";
  const busy = state === "working" || state === "awaiting_approval" || state === "handing_off";
  if (!busy && stopping) setStopping(false);

  const send = async () => {
    if (!free || !draft.trim()) return;
    if (await act({ method: "send", session, text: withQuote(quote, draft) })) {
      setDraft("");
      onQuoteUsed();
    }
  };
  const stop = async () => {
    setStopping(true);
    if (!(await act({ method: "stop", session }))) setStopping(false);
  };
  // An input method confirms its suggestion with the same key.
  const onKeyDown = (event: KeyboardEvent) => {
    if (event.key === "Enter" && !event.shiftKey && !event.nativeEvent.isComposing) {
      event.preventDefault();
      void send();
    }
  };

  return (
    <form
      onSubmit={(event) => {
        event.preventDefault();
        void send();
      }}
    >
      {quote && <Passage quote={quote} onRemove={onQuoteUsed} />}
      <textarea
        aria-label={text("chat.message")}
        value={draft}
        rows={3}
        onChange={(e) => setDraft(e.target.value)}
        onKeyDown={onKeyDown}
      />
      {busy ? (
        <button type="button" onClick={() => void stop()} disabled={stopping}>
          {text(stopping ? "chat.stopping" : "chat.stop")}
        </button>
      ) : (
        <button type="submit" className="primary" disabled={!free || !draft.trim()}>
          {text("chat.send")}
        </button>
      )}
    </form>
  );
}
