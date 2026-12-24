/**
 * file: ui/features/session/entry.tsx
 * importable: yes
 *
 * description: One step of the conversation, drawn according to its kind.
 */

import { createContext, memo, useContext } from "react";
import type { Decision, Entry, Operation } from "../../shared/contract";
import { Markdown } from "../../shared/markdown";
import { Problem } from "../../shared/problem";
import { text } from "../../shared/text";
import { TOOL_NAMES } from "../../shared/tools";

export type OnAnswer = (entry: string, accept: boolean) => void;

/** Stops a job. A context keeps it out of the comparison that decides whether a step is drawn again. */
export const StopJob = createContext<(job: string) => void>(() => {});

/** Opens the conversation of a helper. */
export const OpenSession = createContext<(session: string) => void>(() => {});

/** Draws an entry. A step whose entry did not change is not drawn again. */
export const Step = memo(function Step({ entry, onAnswer }: { entry: Entry; onAnswer: OnAnswer }) {
  const { body } = entry;
  switch (body.kind) {
    case "user":
      return (
        <div className="mine">
          <Markdown text={body.text} />
          {body.delivery !== "delivered" && <small>{text(`delivery.${body.delivery}`)}</small>}
        </div>
      );
    case "agent":
      return (
        <div className="theirs">
          {body.text === null ? <em>{text("chat.missing")}</em> : <Markdown text={body.text} />}
        </div>
      );
    case "command":
      return (
        <div className={`step ${body.progress}`}>
          <div className="row">
            <code>{body.command}</code>
            <small>
              {text(`command.${body.progress}`)}
              {body.exit_code ? ` · ${body.exit_code}` : ""}
            </small>
          </div>
          {entry.job && body.progress === "running" && <Running job={entry.job} />}
          {body.output && (
            <details>
              <summary>{text("command.output")}</summary>
              <pre>{body.output}</pre>
            </details>
          )}
        </div>
      );
    case "files":
      return (
        <div className={`step ${body.progress}`}>
          <div className="row">
            <span>{text("files.title")}</span>
            <small>{text(`command.${body.progress}`)}</small>
          </div>
          <Paths paths={body.paths} />
        </div>
      );
    case "activity":
      return (
        <div className="step">
          <small>{text("activity.title")}</small> <code>{body.label}</code>
        </div>
      );
    case "approval":
      return <Approval id={entry.id} {...body} onAnswer={onAnswer} />;
    case "handoff":
      return (
        <div className={`step ${body.progress}`}>
          <div className="row">
            <span>{body.to ? text("handoff.step", { from: body.from, to: body.to }) : text("handoff.looking")}</span>
            <small>{text(`handoff.${body.progress}`)}</small>
          </div>
          {body.detail && (
            <details>
              <summary>{text("handoff.found")}</summary>
              <Markdown text={body.detail} />
            </details>
          )}
        </div>
      );
    case "helper":
      return (
        <div className={`step ${body.progress}`}>
          <div className="row">
            <span>{body.account ? text("helper.step", { account: body.account }) : text("helper.sameAccount")}</span>
            <small>{text(`helper.${body.progress}`)}</small>
          </div>
          <details>
            <summary>{text("helper.task")}</summary>
            <Markdown text={body.task} />
          </details>
          <Follow session={body.session} />
        </div>
      );
    case "notice":
      return <Problem code={body.code} detail={body.detail} />;
  }
});

function Follow({ session }: { session: string }) {
  const open = useContext(OpenSession);
  return (
    <button type="button" className="link" onClick={() => open(session)}>
      {text("helper.open")}
    </button>
  );
}

// A job goes on without its agent, so it needs its own way to end.
function Running({ job }: { job: string }) {
  const stop = useContext(StopJob);
  return (
    <div className="row">
      <small>{text("job.text")}</small>
      <button type="button" onClick={() => stop(job)}>
        {text("job.stop")}
      </button>
    </div>
  );
}

type ApprovalProps = {
  id: string;
  operation: Operation;
  reason: string | null;
  decision: Decision | null;
  onAnswer: OnAnswer;
};

// The exact operation is always visible, nobody should allow something they cannot read. Once
// answered only the answer stays, the step above it already shows the operation.
function Approval({ id, operation, reason, decision, onAnswer }: ApprovalProps) {
  if (decision) return <p className="answer">{text(`approval.${decision}`)}</p>;
  const title = text(`approval.${operation.type}`);
  return (
    <section className="request" aria-label={title}>
      <strong>{title}</strong>
      {operation.type === "command" && <pre>{operation.command}</pre>}
      {operation.type === "files" && <Paths paths={operation.paths} />}
      {operation.type === "other" && <pre>{`${operation.name}\n${operation.detail}`.trim()}</pre>}
      {operation.type === "helper" && (
        <>
          <p>{[TOOL_NAMES[operation.tool], operation.account].filter(Boolean).join(" · ")}</p>
          <pre>{operation.task}</pre>
          <p className="soft">{text("helper.cost")}</p>
          {/* The only tool that changes files without asking. */}
          {operation.tool === "antigravity" && (
            <p className="soft">{text("tools.files", { tool: TOOL_NAMES.antigravity })}</p>
          )}
        </>
      )}
      {operation.type === "command" && operation.folder && (
        <p className="soft">
          {text("approval.folder")} {operation.folder}
        </p>
      )}
      {reason && <p>{reason}</p>}
      <div className="row">
        <button type="button" className="primary" onClick={() => onAnswer(id, true)}>
          {text("approval.accept")}
        </button>
        <button type="button" onClick={() => onAnswer(id, false)}>
          {text("approval.decline")}
        </button>
      </div>
    </section>
  );
}

function Paths({ paths }: { paths: string[] }) {
  return (
    <ul className="paths">
      {paths.map((path) => (
        <li key={path}>
          <code>{path}</code>
        </li>
      ))}
    </ul>
  );
}
