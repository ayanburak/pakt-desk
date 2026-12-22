/**
 * file: ui/features/document/picture.tsx
 * importable: yes
 *
 * description: Shows an image file of the project.
 */

// NOTE: The page shows a picture as an image element. A script inside an SVG file does not run
// there.

import { useEffect, useState } from "react";
import type { ErrorInfo } from "../../shared/contract";
import { ask, type Listen, toError } from "../../shared/core";
import { Problem } from "../../shared/problem";
import { text } from "../../shared/text";
import { endingOfName, PICTURES } from "./kind";

/** Follows the file on disk, a picture that an agent draws again appears by itself. */
export function Picture({ project, path, listen }: { project: string; path: string; listen: Listen }) {
  const [data, setData] = useState<string | null>(null);
  const [error, setError] = useState<ErrorInfo | null>(null);
  useEffect(() => {
    const load = () =>
      ask("bytes", { method: "read_bytes", project, path })
        .then((answer) => {
          setData(answer.data);
          setError(null);
        })
        .catch((problem) => setError(toError(problem)));
    void load();
    return listen((events) => {
      if (events.some((event) => event.about === "documents" && event.project === project)) void load();
    });
  }, [project, path, listen]);
  return (
    <section className="document" aria-label={path}>
      <header className="row">
        <span className="path" title={path}>
          {path}
        </span>
      </header>
      {error && <Problem {...error} />}
      {data === null ? (
        !error && <p className="card soft">{text("documents.loading")}</p>
      ) : (
        <div className="picture">
          <img src={`data:${PICTURES[endingOfName(path)]};base64,${data}`} alt={path} />
        </div>
      )}
    </section>
  );
}
