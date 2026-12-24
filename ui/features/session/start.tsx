/**
 * file: ui/features/session/start.tsx
 * importable: yes
 *
 * description: Choosing an account and starting a lead session.
 */

import { useEffect, useState } from "react";
import type { Account, ErrorInfo, ToolInfo } from "../../shared/contract";
import { ask, toError } from "../../shared/core";
import { useMemory } from "../../shared/memory";
import { Problem } from "../../shared/problem";
import { text } from "../../shared/text";
import { TOOL_NAMES } from "../../shared/tools";
import { EditAccounts, Limit, useAccounts } from "./accounts";

type Props = { first: boolean; onStart: (account: Account, askFirst: boolean) => Promise<void> };

/** Offers the accounts. The switch starts off, permissions given to the tool itself stay in force. */
export function StartSession({ first, onStart }: Props) {
  const { known, limits, error: failure, change, refresh } = useAccounts();
  const [tools, setTools] = useState<ToolInfo[] | null>(null);
  const [error, setError] = useState<ErrorInfo | null>(null);
  const [wanted, setWanted] = useMemory<string | null>("account", null);
  const [askFirst, setAskFirst] = useState(false);
  const [editing, setEditing] = useState(false);
  const [waiting, setWaiting] = useState(false);

  // Asked each time, the user may have installed one meanwhile.
  useEffect(() => {
    ask("tools", { method: "list_tools" })
      .then((answer) => setTools(answer.tools))
      .catch((problem) => setError(toError(problem)));
  }, []);

  const problem = failure ?? error;
  const infoOf = (account: Account) => tools?.find((info) => info.tool === account.tool && info.version !== null);
  const accounts = known?.accounts ?? [];
  const usable = accounts.filter(infoOf);
  const chosen = usable.find((account) => account.id === wanted) ?? usable[0];
  const info = chosen && infoOf(chosen);
  const start = async () => {
    if (!chosen) return;
    setWaiting(true);
    await onStart(chosen, askFirst);
    setWaiting(false);
  };
  const edit = editing || accounts.length === 0;
  return (
    <section className="card">
      <h1>{text(editing ? "accounts.title" : "sessions.new")}</h1>
      {first && !edit && <p>{text("sessions.empty")}</p>}
      {problem && <Problem {...problem} />}
      {(!tools || !known) && !problem && <p className="soft">{text("tools.loading")}</p>}
      {tools && known && edit && (
        <>
          {accounts.length === 0 && <p>{text(known.found.length > 0 ? "accounts.none" : "tools.none")}</p>}
          <EditAccounts known={known} change={change} />
          {editing && accounts.length > 0 && (
            <button type="button" className="primary" onClick={() => setEditing(false)}>
              {text("accounts.done")}
            </button>
          )}
        </>
      )}
      {tools && known && !edit && (
        <>
          <fieldset className="tools">
            <legend className="hidden">{text("accounts.title")}</legend>
            {accounts.map((account) => (
              <label key={account.id} className="account">
                <input
                  type="radio"
                  name="account"
                  checked={account === chosen}
                  disabled={!infoOf(account)}
                  onChange={() => setWanted(account.id)}
                />
                <span>{account.name}</span>
                <small>{infoOf(account) ? TOOL_NAMES[account.tool] : text("tools.missing")}</small>
                <Limit limit={limits[account.id]} />
              </label>
            ))}
          </fieldset>
          <div className="row">
            <button type="button" className="quiet" onClick={() => setEditing(true)}>
              {text("accounts.edit")}
            </button>
            <button type="button" className="quiet" onClick={refresh}>
              {text("usage.refresh")}
            </button>
          </div>
        </>
      )}
      {!edit && chosen && info && (
        <>
          {info.version !== info.tested && <p className="soft">{text("tools.untested", { version: info.tested })}</p>}
          <label className="row">
            <input type="checkbox" checked={askFirst} onChange={(event) => setAskFirst(event.target.checked)} />
            {text(info.asks_for_files ? "sessions.ask" : "sessions.askCommands")}
          </label>
          <p className="soft">{text("sessions.askHelp", { tool: TOOL_NAMES[chosen.tool] })}</p>
          {!info.asks_for_files && <p>{text("tools.files", { tool: TOOL_NAMES[chosen.tool] })}</p>}
          <button type="button" className="primary" onClick={() => void start()} disabled={waiting}>
            {text("sessions.start", { tool: chosen.name })}
          </button>
        </>
      )}
    </section>
  );
}
