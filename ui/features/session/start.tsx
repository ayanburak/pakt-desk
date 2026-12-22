/**
 * file: ui/features/session/start.tsx
 * importable: yes
 *
 * description: Choosing an AI tool and starting a lead session.
 */

import { useEffect, useState } from "react";
import type { ErrorInfo, Tool, ToolInfo } from "../../shared/contract";
import { ask, toError } from "../../shared/core";
import { useMemory } from "../../shared/memory";
import { Problem } from "../../shared/problem";
import { text } from "../../shared/text";
import { TOOL_NAMES } from "../../shared/tools";

type Props = { first: boolean; onStart: (tool: Tool, askFirst: boolean) => Promise<void> };

/** Offers the tools. The switch starts off, permissions given to the tool itself stay in force. */
export function StartSession({ first, onStart }: Props) {
  const [tools, setTools] = useState<ToolInfo[] | null>(null);
  const [error, setError] = useState<ErrorInfo | null>(null);
  const [wanted, setWanted] = useMemory<Tool | null>("tool", null);
  const [askFirst, setAskFirst] = useState(false);
  const [waiting, setWaiting] = useState(false);

  // Asked each time, the user may have installed one meanwhile.
  useEffect(() => {
    ask("tools", { method: "list_tools" })
      .then((answer) => setTools(answer.tools))
      .catch((problem) => setError(toError(problem)));
  }, []);

  const installed = tools?.filter((info) => info.version !== null) ?? [];
  const chosen = installed.find((info) => info.tool === wanted) ?? installed[0];
  const start = async () => {
    if (!chosen) return;
    setWaiting(true);
    await onStart(chosen.tool, askFirst);
    setWaiting(false);
  };
  return (
    <section className="card">
      <h1>{text("sessions.new")}</h1>
      {first && <p>{text("sessions.empty")}</p>}
      {error && <Problem {...error} />}
      {!tools && !error && <p className="soft">{text("tools.loading")}</p>}
      {tools && installed.length === 0 && <p>{text("tools.none")}</p>}
      {tools && (
        <fieldset className="tools">
          <legend className="hidden">{text("tools.title")}</legend>
          {tools.map((info) => (
            <label key={info.tool} className="row">
              <input
                type="radio"
                name="tool"
                checked={info === chosen}
                disabled={info.version === null}
                onChange={() => setWanted(info.tool)}
              />
              <span>{TOOL_NAMES[info.tool]}</span>
              <small>{info.version ?? text("tools.missing")}</small>
            </label>
          ))}
        </fieldset>
      )}
      {chosen && (
        <>
          {chosen.version !== chosen.tested && (
            <p className="soft">{text("tools.untested", { version: chosen.tested })}</p>
          )}
          <label className="row">
            <input type="checkbox" checked={askFirst} onChange={(event) => setAskFirst(event.target.checked)} />
            {text(chosen.asks_for_files ? "sessions.ask" : "sessions.askCommands")}
          </label>
          <p className="soft">{text("sessions.askHelp", { tool: TOOL_NAMES[chosen.tool] })}</p>
          {!chosen.asks_for_files && <p>{text("tools.files", { tool: TOOL_NAMES[chosen.tool] })}</p>}
          <button type="button" className="primary" onClick={() => void start()} disabled={waiting}>
            {text("sessions.start", { tool: TOOL_NAMES[chosen.tool] })}
          </button>
        </>
      )}
    </section>
  );
}
