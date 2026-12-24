/**
 * file: ui/features/session/sessions.ts
 * importable: yes
 *
 * description: Follows the sessions of an open project and sends the wishes of the user to the core.
 */

// NOTE: Events and answers travel separately, so an event can arrive before the answer to the
// attach request it belongs to. Such events wait in early until the view is there.

import { useCallback, useEffect, useRef, useState } from "react";
import type { ErrorInfo, Request, Session, SessionEvent } from "../../shared/contract";
import { ask, type Listen, toError } from "../../shared/core";
import { apply, begin, type Model } from "./model";

const ACTIVE = ["starting", "working", "awaiting_approval", "awaiting_quota", "handing_off"];

/** What a new session needs. */
export type NewSession = Omit<Extract<Request, { method: "start_session" }>, "method" | "project">;

/** Returns the sessions of a project, their models and the actions on them. */
export function useSessions(project: string, listen: Listen) {
  const [list, setList] = useState<Session[]>([]);
  const [models, setModels] = useState<Record<string, Model>>({});
  const [error, setError] = useState<ErrorInfo | null>(null);
  const current = useRef<Record<string, Model>>({});
  const early = useRef(new Map<string, SessionEvent[]>());

  const put = useCallback((model: Model) => {
    current.current = { ...current.current, [model.session]: model };
    setModels(current.current);
  }, []);

  const refresh = useCallback(async () => {
    const { sessions } = await ask("sessions", { method: "list_sessions", project });
    setList(sessions);
    return sessions;
  }, [project]);

  const attach = useCallback(
    async (session: string) => {
      if (early.current.has(session)) return;
      early.current.set(session, []);
      try {
        const old = current.current[session] ?? null;
        const reply = await ask("attached", { method: "attach", project, session, after: old?.cursor ?? null });
        put(apply(begin(session, reply, old), early.current.get(session) ?? []));
      } catch (problem) {
        setError(toError(problem));
      } finally {
        early.current.delete(session);
      }
    },
    [project, put],
  );

  useEffect(() => {
    const stop = listen((all) => {
      const events = all.filter((event) => event.about === "session");
      const touched = new Set(events.map((event) => event.session));
      for (const session of touched) {
        const own = events.filter((event) => event.session === session);
        const waiting = early.current.get(session);
        const model = current.current[session];
        if (waiting) waiting.push(...own);
        else if (model) {
          const next = apply(model, own);
          put(next);
          if (next.broken) void attach(session);
        }
      }
      if (events.some((event) => event.change.type === "state")) refresh().catch((e) => setError(toError(e)));
    });
    // A session that works is followed from the start, it may be waiting for an answer.
    refresh()
      .then((sessions) => sessions.filter((s) => ACTIVE.includes(s.state)).forEach((s) => void attach(s.id)))
      .catch((e) => setError(toError(e)));
    return stop;
  }, [listen, refresh, attach, put]);

  const act = useCallback(
    async (request: Request) => {
      try {
        await ask("done", request);
        // The only wish that changes the list without a new state.
        if (request.method === "set_quota_policy") await refresh();
        return true;
      } catch (problem) {
        setError(toError(problem));
        return false;
      }
    },
    [refresh],
  );

  const start = useCallback(
    async (wanted: NewSession) => {
      try {
        const { session } = await ask("session", { method: "start_session", project, ...wanted });
        await attach(session.id);
        await refresh();
        return session.id;
      } catch (problem) {
        setError(toError(problem));
        return null;
      }
    },
    [project, attach, refresh],
  );

  return { list, models, error, dismiss: () => setError(null), attach, act, start };
}
