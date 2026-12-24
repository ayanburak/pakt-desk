/**
 * file: ui/features/session/continuity.tsx
 * importable: yes
 *
 * description: What a session does when its account is used up, and moving it to another account.
 */

import { useState } from "react";
import type { QuotaPolicy, Request, Session, SessionState } from "../../shared/contract";
import { Problem } from "../../shared/problem";
import { text } from "../../shared/text";
import { TOOL_NAMES } from "../../shared/tools";
import { Limit, useAccounts } from "./accounts";

type Props = { session: Session; state: SessionState; act: (request: Request) => Promise<boolean> };

// These states leave the conversation in one place, so another account can take it from there.
const MOVABLE: SessionState[] = ["ready", "interrupted", "awaiting_quota"];
const CHOICES = ["ask", "wait", "hand_off"] as const;

/** Shows the current choice. It opens by itself while the session needs a decision. */
export function Continuity({ session, state, act }: Props) {
  const [open, setOpen] = useState(false);
  const { when } = session.policy;
  const stuck = state === "awaiting_quota" && when === "ask";
  return (
    <>
      {(open || stuck) && (
        // A changed policy starts the form again with the stored choice.
        <Panel
          key={JSON.stringify(session.policy)}
          session={session}
          state={state}
          stuck={stuck}
          act={act}
          onDone={() => setOpen(false)}
        />
      )}
      {!stuck && (
        <button type="button" className="quiet" aria-expanded={open} onClick={() => setOpen(!open)}>
          {text("quota.now", { choice: text(`quota.${when}`) })}
        </button>
      )}
    </>
  );
}

function Panel({ session, state, stuck, act, onDone }: Props & { stuck: boolean; onDone: () => void }) {
  const { known, limits, error } = useAccounts();
  const [policy, setPolicy] = useState<QuotaPolicy>(session.policy);
  const accounts = known?.accounts ?? [];
  const own = accounts.find((account) => account.id === session.account);
  // Antigravity cannot be kept from changing files during the check.
  const others = accounts.filter((account) => account !== own && account.tool !== "antigravity");
  const title = text(stuck ? "quota.stuck" : "quota.title");
  const choose = (when: (typeof CHOICES)[number]) =>
    setPolicy(when === "hand_off" ? { when, order: "soonest_reset", other_tools: false } : { when });
  const save = async () => {
    if (await act({ method: "set_quota_policy", session: session.id, policy })) onDone();
  };
  return (
    <section className={stuck ? "request continuity" : "continuity"} aria-label={title}>
      <strong>{title}</strong>
      {own && (
        <div className="account">
          <span>{own.name}</span>
          <small>{TOOL_NAMES[own.tool]}</small>
          <Limit limit={limits[own.id]} />
        </div>
      )}
      {error && <Problem {...error} />}
      <fieldset>
        <legend className="hidden">{title}</legend>
        {CHOICES.map((when) => (
          <label key={when} className="row">
            <input type="radio" name="policy" checked={policy.when === when} onChange={() => choose(when)} />
            {text(`quota.${when}`)}
          </label>
        ))}
      </fieldset>
      {policy.when === "hand_off" && (
        <fieldset className="more">
          <legend>{text("quota.order")}</legend>
          {(["soonest_reset", "listed"] as const).map((order) => (
            <label key={order} className="row">
              <input
                type="radio"
                name="order"
                checked={policy.order === order}
                onChange={() => setPolicy({ ...policy, order })}
              />
              {text(`quota.${order}`)}
            </label>
          ))}
          <label className="row">
            <input
              type="checkbox"
              checked={policy.other_tools}
              onChange={(event) => setPolicy({ ...policy, other_tools: event.target.checked })}
            />
            {text("quota.otherTools")}
          </label>
          <p className="soft">{text("quota.risk")}</p>
        </fieldset>
      )}
      <button type="button" className="primary" onClick={() => void save()} disabled={stuck && policy.when === "ask"}>
        {text("quota.save")}
      </button>
      {MOVABLE.includes(state) && others.length > 0 && (
        <>
          <strong>{text("handoff.title")}</strong>
          <p className="soft">{text("handoff.text")}</p>
          {others.map((account) => (
            <div key={account.id} className="account">
              <span>{account.name}</span>
              <button
                type="button"
                aria-label={text("handoff.startNamed", { name: account.name })}
                onClick={async () => {
                  if (await act({ method: "hand_off", session: session.id, account: account.id })) onDone();
                }}
              >
                {text("handoff.start")}
              </button>
              <Limit limit={limits[account.id]} />
            </div>
          ))}
        </>
      )}
    </section>
  );
}
