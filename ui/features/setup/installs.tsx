/**
 * file: ui/features/setup/installs.tsx
 * importable: yes
 *
 * description: The installed AI tools, their newest versions and the command that installs or updates them.
 */

import { useCallback, useEffect, useState } from "react";
import type { ErrorInfo, Install, Job, Tool, ToolInfo } from "../../shared/contract";
import { ask, toError } from "../../shared/core";
import { Problem } from "../../shared/problem";
import { text } from "../../shared/text";
import { TOOL_NAMES } from "../../shared/tools";

const LOOK = 1000;

type Known = { tools: ToolInfo[]; installs: Install[]; runs: Job[] };

const isNewer = (latest: string, version: string) =>
  latest.localeCompare(version, undefined, { numeric: true, sensitivity: "base" }) > 0;

/** Asks a provider only when the user wants to know and runs only a command the user has seen. */
export function Installs() {
  const [known, setKnown] = useState<Known | null>(null);
  const [latest, setLatest] = useState<Partial<Record<Tool, string | ErrorInfo>>>({});
  const [looking, setLooking] = useState(false);
  const [asked, setAsked] = useState<{ tool: Tool; command: string; places: string[] } | null>(null);
  const [error, setError] = useState<ErrorInfo | null>(null);

  const load = useCallback(async () => {
    try {
      const [{ tools }, { installs, runs }] = await Promise.all([
        ask("tools", { method: "list_tools" }),
        ask("installs", { method: "list_installs" }),
      ]);
      setKnown({ tools, installs, runs });
    } catch (problem) {
      setError(toError(problem));
    }
  }, []);
  useEffect(() => void load(), [load]);

  const run = known?.runs.at(-1);
  const running = run?.state === "running";
  useEffect(() => {
    if (!running) return;
    const clock = setInterval(() => {
      ask("installs", { method: "list_installs" }).then(
        // The versions are read again once the command has ended.
        ({ runs }) => (runs.at(-1)?.state === "running" ? setKnown((old) => old && { ...old, runs }) : void load()),
        () => {},
      );
    }, LOOK);
    return () => clearInterval(clock);
  }, [running, load]);

  const look = async () => {
    setLooking(true);
    const tools = (known?.tools ?? []).filter((info) => info.version).map((info) => info.tool);
    await Promise.all(
      tools.map(async (tool) => {
        const answer = await ask("version", { method: "latest_version", tool }).then(({ version }) => version, toError);
        setLatest((all) => ({ ...all, [tool]: answer }));
      }),
    );
    setLooking(false);
  };
  const start = async (tool: Tool, command: string) => {
    setAsked(null);
    try {
      await ask("done", { method: "run_install", tool, command });
      setError(null);
    } catch (problem) {
      setError(toError(problem));
    }
    await load();
  };

  return (
    <section className="installs" aria-label={text("installs.title")}>
      <div className="row">
        <h2>{text("installs.title")}</h2>
        <button type="button" disabled={looking || !known} onClick={() => void look()}>
          {text(looking ? "installs.looking" : "installs.look")}
        </button>
      </div>
      {error && <Problem {...error} onClose={() => setError(null)} />}
      <ul>
        {known?.tools.map(({ tool, version }) => {
          const install = known.installs.find((one) => one.tool === tool);
          const newest = latest[tool];
          const newer = version && typeof newest === "string" && isNewer(newest, version);
          const command = install?.command;
          return (
            <li key={tool}>
              <div className="row">
                <strong>{TOOL_NAMES[tool]}</strong>
                <span>{version ?? text("tools.missing")}</span>
                <span>
                  {newer && text("installs.newer", { version: newest })}
                  {typeof newest === "string" && !newer && text("installs.current")}
                  {typeof newest === "object" && text("error.setup_no_version")}
                </span>
                {command && (newer || !install.path) && (
                  <button
                    type="button"
                    disabled={running}
                    aria-label={text(version ? "installs.updateNamed" : "installs.installNamed", {
                      tool: TOOL_NAMES[tool],
                    })}
                    onClick={() => setAsked({ tool, command, places: install.places })}
                  >
                    {text(version ? "installs.update" : "installs.install")}
                  </button>
                )}
              </div>
              {install?.path && <small className="path">{install.path}</small>}
              {newer && !command && <p className="soft">{text("installs.manual")}</p>}
              {/* A program that is there but does not answer is a broken installation. */}
              {install?.path && !version && <p className="problem">{text("installs.broken")}</p>}
              {asked?.tool === tool && (
                <div className="ask">
                  <p>{text("installs.command")}</p>
                  <pre>{asked.command}</pre>
                  {asked.places.length > 0 && (
                    <>
                      <p>{text("installs.places")}</p>
                      <pre>{asked.places.join("\n")}</pre>
                      <p className="soft">{text("installs.profile")}</p>
                    </>
                  )}
                  <div className="row">
                    <button type="button" className="primary" onClick={() => void start(tool, asked.command)}>
                      {text("installs.run")}
                    </button>
                    <button type="button" onClick={() => setAsked(null)}>
                      {text("installs.cancel")}
                    </button>
                  </div>
                </div>
              )}
            </li>
          );
        })}
      </ul>
      {run && (
        <details open={running || undefined}>
          <summary>
            {text(
              running
                ? "installs.running"
                : run.state === "finished" && !run.exit_code
                  ? "installs.done"
                  : "installs.failed",
            )}
          </summary>
          <pre>{`${run.command}\n\n${run.output}`}</pre>
          {running && (
            <button
              type="button"
              onClick={() => void ask("done", { method: "stop_install", run: run.id }).catch(() => {})}
            >
              {text("chat.stop")}
            </button>
          )}
        </details>
      )}
    </section>
  );
}
