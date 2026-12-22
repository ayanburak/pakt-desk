/**
 * file: ui/shared/problem.tsx
 * importable: yes
 *
 * description: An explained error with its original English detail on demand.
 */

import { explain, text } from "./text";

/** Shows what happened. The detail stays folded because most readers do not need it. */
export function Problem({ code, detail, onClose }: { code: string; detail: string; onClose?: () => void }) {
  return (
    <div className="problem" role={onClose ? "alert" : undefined}>
      <p>{explain(code)}</p>
      {detail && (
        <details>
          <summary>{text("error.detail")}</summary>
          <pre>{detail}</pre>
        </details>
      )}
      {onClose && (
        <button type="button" className="quiet" onClick={onClose}>
          {text("error.dismiss")}
        </button>
      )}
    </div>
  );
}
