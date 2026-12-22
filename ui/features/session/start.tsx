/**
 * file: ui/features/session/start.tsx
 * importable: yes
 *
 * description: Starting a lead session.
 */

import { useState } from "react";
import { text } from "../../shared/text";

/** Offers to start Codex. The switch starts off, permissions given to the tool itself stay in force. */
export function StartSession({ first, onStart }: { first: boolean; onStart: (askFirst: boolean) => Promise<void> }) {
  const [askFirst, setAskFirst] = useState(false);
  const [waiting, setWaiting] = useState(false);
  const start = async () => {
    setWaiting(true);
    await onStart(askFirst);
    setWaiting(false);
  };
  return (
    <section className="card">
      <h1>{text("sessions.new")}</h1>
      {first && <p>{text("sessions.empty")}</p>}
      <label className="row">
        <input type="checkbox" checked={askFirst} onChange={(event) => setAskFirst(event.target.checked)} />
        {text("sessions.ask")}
      </label>
      <p className="soft">{text("sessions.askHelp")}</p>
      <button type="button" className="primary" onClick={() => void start()} disabled={waiting}>
        {text("sessions.start")}
      </button>
    </section>
  );
}
