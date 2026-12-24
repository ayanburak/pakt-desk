/**
 * file: ui/features/session/question.tsx
 * importable: yes
 *
 * description: A small window for a side question that stays out of the lead conversation.
 */

import { type KeyboardEvent, useEffect, useRef, useState } from "react";
import type { Request, Tool } from "../../shared/contract";
import { text } from "../../shared/text";
import { TOOL_NAMES } from "../../shared/tools";
import { Conversation } from "./conversation";
import { lastAnswer, type Model } from "./model";
import { Passage, type Quote } from "./quote";

/** Where the window appears, measured from the corner of the page. */
export type Spot = { x: number; y: number };

type Props = {
  quote: Quote | null;
  spot: Spot | null;
  tool: Tool;
  /** Missing until the first question has been asked. */
  model: Model | null;
  /** True while the messages of an existing question are on their way. */
  waiting: boolean;
  act: (request: Request) => Promise<boolean>;
  onAsk: (question: string) => Promise<void>;
  /** Puts the answer into the message field of the lead conversation. */
  onHand?: (answer: string) => void;
  onClose: () => void;
};

const WIDTH = 440;
const HEIGHT = 460;

/** Asks a question and continues it in the same window. */
export function Question({ quote, spot, tool, model, waiting, act, onAsk, onHand, onClose }: Props) {
  const [draft, setDraft] = useState("");
  const [asking, setAsking] = useState(false);
  const box = useRef<HTMLElement>(null);
  const back = useRef<Element | null>(null);

  // The focus returns to where it was, a keyboard user continues at the same place.
  useEffect(() => {
    back.current = document.activeElement;
    box.current?.querySelector("textarea")?.focus();
    return () => (back.current as HTMLElement | null)?.focus?.();
  }, []);

  const submit = async () => {
    if (!draft.trim() || asking) return;
    setAsking(true);
    await onAsk(draft);
    setAsking(false);
  };
  const onKeyDown = (event: KeyboardEvent) => {
    if (event.key === "Escape") onClose();
    if (event.key === "Enter" && !event.shiftKey && !event.nativeEvent.isComposing) {
      event.preventDefault();
      void submit();
    }
  };
  const answer = model && lastAnswer(model);
  const left = Math.max(12, Math.min(spot?.x ?? innerWidth, innerWidth - WIDTH - 12));
  const top = Math.max(12, Math.min(spot?.y ?? innerHeight, innerHeight - HEIGHT - 12));

  return (
    <section
      ref={box}
      className="question"
      role="dialog"
      aria-label={text("questions.title")}
      style={{ left, top, width: WIDTH, height: model ? HEIGHT : undefined, maxHeight: HEIGHT }}
    >
      <header className="row">
        <small>
          {text("questions.note", { tool: TOOL_NAMES[tool] })}
          {/* Only Claude Code can be started without any tool of its own. */}
          {tool !== "claude" && ` ${text("questions.open")}`}
        </small>
        <button type="button" className="quiet" onClick={onClose}>
          {text("questions.close")}
        </button>
      </header>
      {model ? (
        <>
          <Conversation key={model.session} model={model} act={act} />
          {answer && onHand && (
            <button type="button" className="hand" onClick={() => onHand(answer)}>
              {text("questions.hand")}
            </button>
          )}
        </>
      ) : waiting ? (
        <p className="soft">{text("documents.loading")}</p>
      ) : (
        <form
          onSubmit={(event) => {
            event.preventDefault();
            void submit();
          }}
        >
          {quote && <Passage quote={quote} />}
          <textarea
            aria-label={text("questions.field")}
            placeholder={text("questions.field")}
            value={draft}
            rows={3}
            onChange={(event) => setDraft(event.target.value)}
            onKeyDown={onKeyDown}
          />
          <button type="submit" className="primary" disabled={!draft.trim() || asking}>
            {text("questions.ask")}
          </button>
        </form>
      )}
    </section>
  );
}
