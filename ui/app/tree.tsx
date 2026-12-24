/**
 * file: ui/app/tree.tsx
 * importable: yes
 *
 * description: The sessions of a project in the sidebar, with the helpers below the agent that asked for them.
 */

import type { Session } from "../shared/contract";
import { text } from "../shared/text";
import { TOOL_NAMES } from "../shared/tools";

const RUNNING: Session["state"][] = ["starting", "working", "awaiting_approval", "awaiting_quota", "handing_off"];
// These states are the ones a stop request can end.
const STOPPABLE: Session["state"][] = ["working", "awaiting_approval", "awaiting_quota", "handing_off"];

type Props = {
  list: Session[];
  /** Every session of the project. The helpers are found here. */
  all?: Session[];
  current: string | null;
  stateOf: (session: Session) => Session["state"];
  onPick: (session: string) => void;
  onStop?: (session: string) => void;
};

/** Shows sessions. A stop button appears only while there is something to stop. */
export function SessionTree({ list, all = [], current, stateOf, onPick, onStop }: Props) {
  return (
    <ul className="list">
      {list.map((session) => {
        const name = session.title || text("sessions.untitled");
        const state = stateOf(session);
        const helpers = all.filter((other) => other.parent === session.id);
        const busy = helpers.filter((helper) => RUNNING.includes(stateOf(helper)));
        const done = helpers.filter((helper) => !busy.includes(helper));
        const branch = (some: Session[]) => (
          <SessionTree list={some} current={current} stateOf={stateOf} onPick={onPick} onStop={onStop} />
        );
        return (
          <li key={session.id}>
            <div className="branch">
              <button
                type="button"
                aria-current={session.id === current || undefined}
                onClick={() => onPick(session.id)}
              >
                <span>{name}</span>
                <small className={`state ${state}`}>
                  {TOOL_NAMES[session.tool]} · {session.origin ?? text(`state.${state}`)}
                </small>
              </button>
              {onStop && STOPPABLE.includes(state) && (
                <button
                  type="button"
                  className="end"
                  title={text("sessions.stop")}
                  aria-label={text("sessions.stopNamed", { name })}
                  onClick={() => onStop(session.id)}
                >
                  ■
                </button>
              )}
            </div>
            {busy.length > 0 && branch(busy)}
            {done.length > 0 && (
              <details open={done.some((helper) => helper.id === current) || undefined}>
                <summary>{text("helpers.done", { count: String(done.length) })}</summary>
                {branch(done)}
              </details>
            )}
          </li>
        );
      })}
    </ul>
  );
}
