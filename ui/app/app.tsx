/**
 * file: ui/app/app.tsx
 * importable: yes
 *
 * description: Leads from the connection over folder and trust to the open project.
 */

import { useCallback, useEffect, useRef, useState } from "react";
import { OpenProject } from "../features/session/project";
import type { Listen } from "../features/session/sessions";
import { Start, Trust } from "../features/start/start";
import type { ErrorInfo, Project, SessionEvent } from "../shared/contract";
import { ask, chooseFolder, connect, startFolder, toError } from "../shared/core";
import { Problem } from "../shared/problem";
import { text } from "../shared/text";

type Place =
  | { at: "connecting" }
  | { at: "lost"; error: ErrorInfo | null }
  | { at: "start"; recent: Project[] }
  | { at: "trust"; project: Project }
  | { at: "open"; project: Project };

/** The whole window. */
export function App() {
  const [place, setPlace] = useState<Place>({ at: "connecting" });
  const [error, setError] = useState<ErrorInfo | null>(null);
  const listeners = useRef(new Set<(events: SessionEvent[]) => void>());
  // The folder to return to after a lost connection, at first the one from the command line.
  const folder = useRef<string | null>(null);

  const listen: Listen = useCallback((listener) => {
    listeners.current.add(listener);
    return () => listeners.current.delete(listener);
  }, []);

  const showStart = useCallback(async () => {
    folder.current = null;
    setPlace({ at: "start", recent: (await ask("projects", { method: "recent_projects" })).projects });
  }, []);

  const open = useCallback(
    async (path: string) => {
      setError(null);
      try {
        const { project, trusted } = await ask("project", { method: "open_project", path });
        folder.current = project.path;
        setPlace({ at: trusted ? "open" : "trust", project });
      } catch (problem) {
        setError(toError(problem));
        await showStart();
      }
    },
    [showStart],
  );

  const begin = useCallback(async () => {
    setPlace({ at: "connecting" });
    try {
      await connect(
        (events) => listeners.current.forEach((listener) => void listener(events)),
        () => setPlace({ at: "lost", error: null }),
      );
      if (folder.current) await open(folder.current);
      else await showStart();
    } catch (problem) {
      setPlace({ at: "lost", error: toError(problem) });
    }
  }, [open, showStart]);

  useEffect(() => {
    startFolder()
      .then((path) => {
        folder.current = path;
      })
      .catch((problem) => setError(toError(problem)))
      .finally(() => void begin());
  }, [begin]);

  const guard = (work: Promise<unknown>) => void work.catch((problem) => setError(toError(problem)));

  return (
    <>
      {error && <Problem {...error} onClose={() => setError(null)} />}
      {place.at === "connecting" && <p className="card soft">{text("core.connecting")}</p>}
      {place.at === "lost" && (
        <main className="card">
          {place.error ? <Problem {...place.error} /> : <p>{text("core.lost")}</p>}
          <button type="button" className="primary" onClick={() => void begin()}>
            {text("core.again")}
          </button>
        </main>
      )}
      {place.at === "start" && (
        <Start
          recent={place.recent}
          onOpen={(path) => void open(path)}
          onChoose={() => guard(chooseFolder().then((path) => (path ? open(path) : undefined)))}
        />
      )}
      {place.at === "trust" && (
        <Trust
          project={place.project}
          onBack={() => guard(ask("done", { method: "close_project", project: place.project.id }).then(showStart))}
          onAccept={() =>
            guard(
              ask("done", { method: "trust_project", project: place.project.id }).then(() =>
                setPlace({ at: "open", project: place.project }),
              ),
            )
          }
        />
      )}
      {place.at === "open" && (
        <OpenProject
          key={place.project.id}
          project={place.project}
          listen={listen}
          onClose={() => guard(showStart())}
        />
      )}
    </>
  );
}
