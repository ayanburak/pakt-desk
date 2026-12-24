/**
 * file: ui/features/session/accounts.tsx
 * importable: yes
 *
 * description: The accounts of the user with their limits, and the view that adds, names and orders them.
 */

import { useCallback, useEffect, useState } from "react";
import type { Account, ErrorInfo, Request, Setup, Tool, Usage } from "../../shared/contract";
import { ask, toError } from "../../shared/core";
import { language, text } from "../../shared/text";
import { TOOL_NAMES } from "../../shared/tools";

type Known = { accounts: Account[]; found: Setup[] };
type Limits = Record<string, Usage | ErrorInfo>;

/** Returns the accounts, their limits and a function that changes them. */
export function useAccounts() {
  const [known, setKnown] = useState<Known | null>(null);
  const [limits, setLimits] = useState<Limits>({});
  const [error, setError] = useState<ErrorInfo | null>(null);

  const load = useCallback(async () => {
    try {
      setKnown(await ask("accounts", { method: "list_accounts" }));
    } catch (problem) {
      setError(toError(problem));
    }
  }, []);
  useEffect(() => void load(), [load]);

  const change = async (request: Request) => {
    try {
      setError(null);
      await ask("done", request);
    } catch (problem) {
      setError(toError(problem));
    }
    await load();
  };

  // The tools are asked beside each other, a slow one does not hold up the rest.
  const read = useCallback((ids: string[], fresh: boolean) => {
    for (const account of ids) {
      ask("usage", { method: "read_usage", account, fresh })
        .then(({ usage }) => usage, toError)
        .then((limit) => setLimits((all) => ({ ...all, [account]: limit })));
    }
  }, []);
  const ids = known?.accounts.map((account) => account.id).join(" ") ?? "";
  useEffect(() => read(ids.split(" ").filter(Boolean), false), [ids, read]);

  return { known, limits, error, change, refresh: () => read(ids.split(" ").filter(Boolean), true) };
}

const HOUR = 60;
const DAY = 24 * HOUR;

// Providers may change the length of a window, so the name follows from the length.
function span(minutes: number): string {
  if (minutes === 7 * DAY) return text("usage.week");
  return minutes >= DAY
    ? text("usage.days", { count: `${Math.round(minutes / DAY)}` })
    : text("usage.hours", { count: `${Math.round(minutes / HOUR)}` });
}

const clock = new Intl.DateTimeFormat(language, { weekday: "short", hour: "2-digit", minute: "2-digit" });

/** Shows how much of each limit is used and when it starts over. */
export function Limit({ limit }: { limit: Usage | ErrorInfo | undefined }) {
  if (!limit) return <small>{text("usage.loading")}</small>;
  if ("code" in limit) {
    return (
      <small title={limit.detail}>
        {text(limit.code === "usage_unsupported" ? "usage.unknown" : "usage.unreadable")}
      </small>
    );
  }
  return (
    <span className="limits">
      {limit.windows.map((window) => (
        <small key={window.minutes}>
          <span>{span(window.minutes)}</span>
          <span className="meter">
            <span style={{ width: `${Math.min(100, window.used)}%` }} />
          </span>
          <span>{text("usage.used", { percent: `${window.used}` })}</span>
          <span>{window.resets && text("usage.resets", { time: clock.format(window.resets * 1000) })}</span>
        </small>
      ))}
    </span>
  );
}

type EditProps = { known: Known; change: (request: Request) => Promise<void> };

/** Adds, names, orders and removes accounts. */
export function EditAccounts({ known: { accounts, found }, change }: EditProps) {
  const move = (at: number, by: number) => {
    const order = accounts.map((account) => account.id);
    [order[at], order[at + by]] = [order[at + by] as string, order[at] as string];
    void change({ method: "arrange_accounts", accounts: order });
  };
  return (
    <>
      {accounts.length > 0 && (
        <ol className="accounts">
          {accounts.map((account, at) => (
            <li key={account.id}>
              <div className="row">
                <input
                  type="text"
                  aria-label={text("accounts.name")}
                  defaultValue={account.name}
                  onBlur={({ target }) => {
                    const name = target.value.trim();
                    if (!name) target.value = account.name;
                    else if (name !== account.name)
                      void change({ method: "rename_account", account: account.id, name });
                  }}
                />
                <button
                  type="button"
                  aria-label={text("accounts.upNamed", { name: account.name })}
                  disabled={at === 0}
                  onClick={() => move(at, -1)}
                >
                  {text("accounts.up")}
                </button>
                <button
                  type="button"
                  aria-label={text("accounts.downNamed", { name: account.name })}
                  disabled={at === accounts.length - 1}
                  onClick={() => move(at, 1)}
                >
                  {text("accounts.down")}
                </button>
                <button
                  type="button"
                  className="quiet"
                  aria-label={text("accounts.removeNamed", { name: account.name })}
                  onClick={() => void change({ method: "remove_account", account: account.id })}
                >
                  {text("accounts.remove")}
                </button>
              </div>
              <small>
                {TOOL_NAMES[account.tool]} · <span className="path">{account.home}</span>
              </small>
            </li>
          ))}
        </ol>
      )}
      {accounts.length > 0 && <p className="soft">{text("accounts.removeHelp")}</p>}
      {found.length > 0 && (
        <>
          <h2>{text("accounts.found")}</h2>
          <ul className="accounts">
            {found.map(({ tool, home }) => (
              <li key={`${tool} ${home}`} className="row">
                <span>
                  {TOOL_NAMES[tool]} <small className="path">{home}</small>
                </span>
                <button
                  type="button"
                  aria-label={text("accounts.addNamed", { name: home })}
                  onClick={() => void change({ method: "add_account", tool, home, name: nameOf(tool, home) })}
                >
                  {text("accounts.add")}
                </button>
              </li>
            ))}
          </ul>
        </>
      )}
    </>
  );
}

// The folder of a second account carries its number, which makes a good first name. The folder of
// Antigravity is named after something else.
const nameOf = (tool: Tool, home: string) =>
  tool === "antigravity" ? tool : home.split("/").pop()?.replace(/^\./, "") || home;
