/**
 * file: ui/features/decision/decisions.ts
 * importable: yes
 *
 * description: Follows the decisions of an open project and sends the answers of the user to the core.
 */

import { useCallback, useEffect, useMemo, useState } from "react";
import { calm } from "../../shared/calm";
import type { ErrorInfo, Ruling, Verdict } from "../../shared/contract";
import { ask, type Listen, toError } from "../../shared/core";

/** The text of a proposal while the user works on it. */
export type Wording = Omit<Extract<Verdict, { is: "approve" }>, "is">;

/** Returns the decisions, the changed proposals and the way to answer them. */
export function useDecisions(project: string, listen: Listen) {
  const [list, setList] = useState<Ruling[]>([]);
  // Kept here, so a look at the document in another tab does not cost the changes.
  const [edits, setEdits] = useState<Record<string, Wording>>({});
  const [error, setError] = useState<ErrorInfo | null>(null);

  const load = useCallback(async () => {
    try {
      setList((await ask("decisions", { method: "list_decisions", project })).decisions);
    } catch (problem) {
      setError(toError(problem));
    }
  }, [project]);
  const refresh = useMemo(() => calm(load), [load]);
  useEffect(() => {
    void load();
    // A changed file can hold the text of a decision.
    return listen((events) => {
      if (events.some((e) => (e.about === "decisions" || e.about === "documents") && e.project === project)) refresh();
    });
  }, [load, refresh, listen, project]);

  const settle = useCallback(
    async (decision: string, verdict: Verdict) => {
      try {
        await ask("done", { method: "settle_decision", project, decision, verdict });
        setError(null);
      } catch (problem) {
        setError(toError(problem));
      }
      await load();
    },
    [project, load],
  );
  const edit = useCallback((id: string, wording: Wording) => setEdits((all) => ({ ...all, [id]: wording })), []);
  return { list, edits, edit, settle, error, dismiss: () => setError(null) };
}
