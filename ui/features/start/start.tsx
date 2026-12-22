/**
 * file: ui/features/start/start.tsx
 * importable: yes
 *
 * description: Choosing a folder and confirming trust before any agent can run in it.
 */

import type { Project } from "../../shared/contract";
import { text } from "../../shared/text";

/** Offers a folder dialog and the projects opened before. */
export function Start({
  recent,
  onChoose,
  onOpen,
}: {
  recent: Project[];
  onChoose: () => void;
  onOpen: (path: string) => void;
}) {
  return (
    <main className="card">
      <h1>{text("start.title")}</h1>
      <p>{text("start.text")}</p>
      <button type="button" className="primary" onClick={onChoose}>
        {text("start.choose")}
      </button>
      {recent.length > 0 && (
        <section>
          <h2>{text("start.recent")}</h2>
          <ul className="list">
            {recent.map((project) => (
              <li key={project.id}>
                <button type="button" onClick={() => onOpen(project.path)}>
                  <strong>{project.name}</strong>
                  <small>{project.path}</small>
                </button>
              </li>
            ))}
          </ul>
        </section>
      )}
    </main>
  );
}

/** Asks on every opening, an earlier answer is not remembered. */
export function Trust({ project, onAccept, onBack }: { project: Project; onAccept: () => void; onBack: () => void }) {
  return (
    <main className="card">
      <h1>{text("trust.title")}</h1>
      <p className="path">{project.path}</p>
      <p>{text("trust.text")}</p>
      <div className="row">
        <button type="button" className="primary" onClick={onAccept}>
          {text("trust.accept")}
        </button>
        <button type="button" onClick={onBack}>
          {text("trust.back")}
        </button>
      </div>
    </main>
  );
}
