/**
 * file: ui/features/session/project.tsx
 * importable: yes
 *
 * description: An open project with its session list and the chosen conversation.
 */

import { useEffect, useState } from "react";
import type { Project } from "../../shared/contract";
import { Problem } from "../../shared/problem";
import { text } from "../../shared/text";
import { Conversation } from "./conversation";
import { type Listen, useSessions } from "./sessions";

/** Shows a trusted project. */
export function OpenProject({ project, listen, onClose }: { project: Project; listen: Listen; onClose: () => void }) {
  const { list, models, error, dismiss, attach, act, start } = useSessions(project.id, listen);
  const [picked, setPicked] = useState<string | null>(null);
  const [creating, setCreating] = useState(false);
  // The most recent session opens first, so a returning user continues where work stopped.
  const chosen = creating ? null : (picked ?? list[0]?.id ?? null);
  const model = chosen ? models[chosen] : undefined;
  const missing = chosen && !model ? chosen : null;
  useEffect(() => {
    if (missing) void attach(missing);
  }, [missing, attach]);

  const pick = (session: string) => {
    setPicked(session);
    setCreating(false);
  };
  const close = async () => {
    if (await act({ method: "close_project", project: project.id })) onClose();
  };

  return (
    <div className="project">
      <nav aria-label={text("sessions.title")}>
        <strong title={project.path}>{project.name}</strong>
        <h2>{text("sessions.title")}</h2>
        <ul className="list">
          {list.map((session) => (
            <li key={session.id}>
              <button type="button" aria-current={session.id === chosen || undefined} onClick={() => pick(session.id)}>
                <span>{session.title || text("sessions.untitled")}</span>
                <small>{text(`state.${models[session.id]?.state ?? session.state}`)}</small>
              </button>
            </li>
          ))}
        </ul>
        <button type="button" onClick={() => setCreating(true)}>
          {text("sessions.new")}
        </button>
        <button type="button" className="quiet" onClick={() => void close()}>
          {text("sessions.close")}
        </button>
      </nav>
      <main>
        {error && <Problem {...error} onClose={dismiss} />}
        {model ? (
          <Conversation key={model.session} model={model} act={act} />
        ) : (
          !chosen && (
            <NewSession
              first={list.length === 0}
              onStart={async (askFirst) => {
                const session = await start(askFirst ? "ask_first" : "tool_settings");
                if (session) pick(session);
              }}
            />
          )
        )}
      </main>
    </div>
  );
}

// The switch starts off, the permissions the user gave to the tool itself stay in force.
function NewSession({ first, onStart }: { first: boolean; onStart: (askFirst: boolean) => Promise<void> }) {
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
