/**
 * file: ui/app/closing.tsx
 * importable: yes
 *
 * description: Decides with the user what happens to running work when the window closes.
 */

import { useEffect, useRef, useState } from "react";
import type { Session } from "../shared/contract";
import { ask, beforeClose } from "../shared/core";
import { leave } from "../shared/leave";
import { text } from "../shared/text";
import { TOOL_NAMES } from "../shared/tools";

// A core that does not answer must not keep the window open.
const PATIENCE = 3000;

const WORKING: Session["state"][] = ["starting", "working", "awaiting_approval", "awaiting_quota", "handing_off"];

type Question = { sessions: Session[]; answer: (close: boolean) => void };

/** Waits for the window to close and asks only when an agent still works. */
export function Closing() {
  const [question, setQuestion] = useState<Question | null>(null);
  const [stopping, setStopping] = useState(false);
  const box = useRef<HTMLDialogElement>(null);

  useEffect(
    () =>
      beforeClose(async () => {
        await leave();
        const sessions = await Promise.race([
          ask("sessions", { method: "list_active" }).then((answer) => answer.sessions),
          new Promise<Session[]>((resolve) => setTimeout(() => resolve([]), PATIENCE)),
        ]).catch(() => []);
        if (sessions.length === 0) return true;
        return new Promise<boolean>((answer) =>
          setQuestion((old) => {
            old?.answer(false);
            return { sessions, answer };
          }),
        );
      }),
    [],
  );
  useEffect(() => {
    if (question && !box.current?.open) box.current?.showModal?.();
  }, [question]);

  if (!question) return null;
  // A session that is here without working only has long jobs left.
  const working = question.sessions.some((session) => WORKING.includes(session.state));
  const finish = (close: boolean) => {
    question.answer(close);
    setQuestion(null);
    setStopping(false);
  };
  const stop = async () => {
    setStopping(true);
    // The core ends together with its last work. A failure here leaves nothing to decide.
    await ask("done", { method: "stop_all" }).catch(() => {});
    finish(true);
  };
  return (
    <dialog
      ref={box}
      aria-labelledby="closing-title"
      onCancel={(event) => {
        event.preventDefault();
        if (!stopping) finish(false);
      }}
    >
      <h1 id="closing-title">{text(working ? "closing.title" : "closing.jobs")}</h1>
      <ul>
        {question.sessions.map((session) => (
          <li key={session.id}>
            {session.title || text("sessions.untitled")}
            <small>
              {" "}
              {TOOL_NAMES[session.tool]} ·{" "}
              {WORKING.includes(session.state) ? text(`state.${session.state}`) : text("closing.job")}
            </small>
          </li>
        ))}
      </ul>
      <p className="soft">{text(working ? "closing.text" : "closing.jobsText")}</p>
      <div className="choices">
        <button type="button" className="primary" disabled={stopping} onClick={() => finish(true)}>
          {text("closing.continue")}
        </button>
        <button type="button" disabled={stopping} onClick={() => void stop()}>
          {text(stopping ? "chat.stopping" : "closing.stop")}
        </button>
        <button type="button" className="quiet" disabled={stopping} onClick={() => finish(false)}>
          {text("closing.stay")}
        </button>
      </div>
    </dialog>
  );
}
