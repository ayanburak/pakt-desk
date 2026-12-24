/**
 * file: ui/features/setup/view.tsx
 * importable: yes
 *
 * description: What each account would use in this project, with switches and a way into every file.
 */

import type { AccountSetup, Resource } from "../../shared/contract";
import type { Listen } from "../../shared/core";
import { useMemory } from "../../shared/memory";
import { Problem } from "../../shared/problem";
import { text } from "../../shared/text";
import { FileWork } from "./file";
import { Installs } from "./installs";
import { type Desk, sharers, useSetup } from "./setup";

const KINDS: Resource["kind"][] = ["instructions", "skill", "mcp", "hook", "settings"];

type Props = Desk & { project: string; listen: Listen };

/** Shows one account at a time, or the file that is being changed. */
export function SetupView({ project, listen, ...desk }: Props) {
  const { accounts, error, dismiss, work, onWork, open, turn, save } = useSetup(project, listen, desk);
  const [picked, setPicked] = useMemory<string | null>("setup:account", null);
  const own = accounts?.find(({ account }) => account.id === picked) ?? accounts?.[0];
  const problem = error && <Problem {...error} onClose={dismiss} />;
  if (work) {
    return (
      <>
        {problem}
        <FileWork work={work} onWork={onWork} onSave={save} />
      </>
    );
  }
  const row = (setup: AccountSetup) => (resource: Resource, at: number) => (
    <Row
      key={`${resource.path} ${resource.name} ${at}`}
      resource={resource}
      shared={sharers(accounts ?? [], setup, resource)}
      onOpen={open}
      onTurn={(on) => turn(setup.account.id, resource, on)}
    />
  );
  return (
    <section className="setup" aria-label={text("setup.title")}>
      {problem}
      {accounts?.length === 0 && <p className="soft">{text("setup.none")}</p>}
      {accounts && accounts.length > 0 && (
        <fieldset className="pick">
          <legend className="soft">{text("setup.which")}</legend>
          {accounts.map((setup) => (
            <label key={setup.account.id}>
              <input type="radio" name="setup" checked={setup === own} onChange={() => setPicked(setup.account.id)} />
              {setup.account.name}
              {setup.resources.some((r) => r.fault) && <small className="fault">{text("setup.faulty")}</small>}
            </label>
          ))}
        </fieldset>
      )}
      {own &&
        KINDS.map((kind) => {
          const found = own.resources.filter((r) => r.kind === kind);
          if (found.length === 0) return null;
          const [supplied, chosen] = [
            found.filter((r) => r.scope === "built_in"),
            found.filter((r) => r.scope !== "built_in"),
          ];
          return (
            <section key={kind} aria-label={text(`setup.${kind}`)}>
              <h2>{text(`setup.${kind}`)}</h2>
              <ul>{chosen.map(row(own))}</ul>
              {supplied.length > 0 && (
                <details>
                  <summary>{text("setup.supplied", { count: String(supplied.length) })}</summary>
                  <ul>{supplied.map(row(own))}</ul>
                </details>
              )}
            </section>
          );
        })}
      {own && <p className="soft">{text(own.resources.length > 0 ? "setup.proof" : "setup.empty")}</p>}
      <Installs />
    </section>
  );
}

type RowProps = {
  resource: Resource;
  shared: string[];
  onOpen: (path: string) => Promise<void>;
  onTurn: (on: boolean) => Promise<void>;
};

function Row({ resource, shared, onOpen, onTurn }: RowProps) {
  const { name, path, source, state, scope, detail, fault } = resource;
  const off = state === "off";
  return (
    <li className={off ? "off" : undefined}>
      <div className="row">
        {resource.editable && source ? (
          <button type="button" className="link" onClick={() => void onOpen(source)}>
            {name}
          </button>
        ) : (
          <span>{name}</span>
        )}
        {scope === "project" && <small>{text("setup.project")}</small>}
        {scope === "computer" && <small>{text("setup.computer")}</small>}
        {state !== "on" && <small>{text(`setup.${state}`)}</small>}
        {resource.switch && source && (
          <button
            type="button"
            aria-label={text(off ? "setup.turnOnNamed" : "setup.turnOffNamed", { name })}
            onClick={() => void onTurn(off)}
          >
            {text(off ? "setup.turnOn" : "setup.turnOff")}
          </button>
        )}
      </div>
      {detail && <small className="path">{detail === "import" ? text("setup.import") : detail}</small>}
      <small className="path">{resource.linked && source ? `${path} → ${source}` : path}</small>
      {shared.length > 0 && <small>{text("setup.shared", { accounts: shared.join(", ") })}</small>}
      {fault && <small className="fault">{text(`setup.${fault}`)}</small>}
    </li>
  );
}
