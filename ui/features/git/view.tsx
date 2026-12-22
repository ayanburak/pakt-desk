/**
 * file: ui/features/git/view.tsx
 * importable: yes
 *
 * description: The changed files, their comparisons and the history of a repository.
 */

import { useCallback, useEffect, useMemo, useState } from "react";
import { calm } from "../../shared/calm";
import type { Commit, ErrorInfo, FileChange, GitStatus, Side } from "../../shared/contract";
import { ask, type Listen, toError } from "../../shared/core";
import { Problem } from "../../shared/problem";
import { language, text } from "../../shared/text";
import { isBinary, linesOf } from "./patch";

// The core answers with this many commits at once.
const PAGE = 100;
// Longer comparisons are cut. Drawing them would freeze the window for a moment.
const LINES = 3000;

type Props = { project: string; listen: Listen; onOpen: (path: string) => void };
type Chosen = { path: string; side: Side };

/** Shows the repository. Nothing here changes it. */
export function GitView({ project, listen, onOpen }: Props) {
  const [status, setStatus] = useState<GitStatus | null | undefined>(undefined);
  const [commits, setCommits] = useState<Commit[]>([]);
  const [more, setMore] = useState(false);
  const [commit, setCommit] = useState<Commit | null>(null);
  const [changes, setChanges] = useState<FileChange[]>([]);
  const [chosen, setChosen] = useState<Chosen | null>(null);
  const [version, setVersion] = useState(0);
  const [error, setError] = useState<ErrorInfo | null>(null);
  const fail = useCallback((problem: unknown) => setError(toError(problem)), []);

  const refresh = useMemo(
    () =>
      calm(async () => {
        try {
          const { status } = await ask("git_status", { method: "git_status", project });
          setStatus(status);
          if (!status) return;
          const { commits } = await ask("git_log", { method: "git_log", project, skip: 0 });
          // Pages that were loaded later stay only while they still follow the first one.
          setCommits((old) => (old[0]?.id === commits[0]?.id && old.length > commits.length ? old : commits));
          setMore((old) => old || commits.length === PAGE);
          setVersion((n) => n + 1);
          setError(null);
        } catch (problem) {
          fail(problem);
        }
      }),
    [project, fail],
  );
  useEffect(() => {
    refresh();
    return listen((events) => {
      if (events.some((event) => event.about === "documents" && event.project === project)) refresh();
    });
  }, [refresh, listen, project]);

  const next = async () => {
    try {
      const answer = await ask("git_log", { method: "git_log", project, skip: commits.length });
      setCommits((old) => [...old, ...answer.commits.filter((c) => !old.some((o) => o.id === c.id))]);
      setMore(answer.commits.length === PAGE);
    } catch (problem) {
      fail(problem);
    }
  };
  const show = async (wanted: Commit) => {
    setCommit(wanted);
    setChanges([]);
    setChosen(null);
    try {
      const answer = await ask("git_changes", { method: "git_commit", project, commit: wanted.id });
      setChanges(answer.changes);
      const first = answer.changes[0];
      if (first) setChosen({ path: first.path, side: { of: "commit", commit: wanted.id } });
    } catch (problem) {
      fail(problem);
    }
  };
  const pick = (change: FileChange, side: Side) => {
    if (side.of !== "commit") setCommit(null);
    setChosen({ path: change.path, side });
  };

  if (status === undefined)
    return error ? (
      <div className="card">
        <Problem {...error} />
      </div>
    ) : (
      <p className="card soft">{text("documents.loading")}</p>
    );
  if (status === null) return <p className="card soft">{text("git.none")}</p>;
  const staged = status.changes.filter((change) => change.staged);
  const open = status.changes.filter((change) => !change.staged);
  const sideOf = (change: FileChange): Side =>
    change.staged ? { of: "staged" } : { of: change.kind === "untracked" ? "untracked" : "unstaged" };
  const isChosen = (change: FileChange) =>
    chosen?.path === change.path && !commit && chosen.side.of === sideOf(change).of;

  return (
    <section className="git" aria-label="Git">
      <div className="history">
        <p className="soft">{status.branch ? text("git.branch", { name: status.branch }) : text("git.detached")}</p>
        {status.changes.length === 0 && <p className="soft">{text("git.clean")}</p>}
        {open.length > 0 && <h2>{text("git.changes")}</h2>}
        <Changes list={open} isChosen={isChosen} onPick={(change) => pick(change, sideOf(change))} />
        {staged.length > 0 && <h2>{text("git.staged")}</h2>}
        <Changes list={staged} isChosen={isChosen} onPick={(change) => pick(change, sideOf(change))} />
        <h2>{text("git.history")}</h2>
        {commits.length === 0 && <p className="soft">{text("git.noCommits")}</p>}
        <ul className="list">
          {commits.map((item) => (
            <li key={item.id}>
              <button
                type="button"
                aria-current={item.id === commit?.id || undefined}
                title={item.subject}
                onClick={() => void show(item)}
              >
                <span>{item.subject || item.id.slice(0, 8)}</span>
                <small>{[...item.refs, item.author, when(item.time)].join(" · ")}</small>
              </button>
            </li>
          ))}
        </ul>
        {more && (
          <button type="button" className="quiet" onClick={() => void next()}>
            {text("git.more")}
          </button>
        )}
      </div>
      <div className="detail">
        {error && <Problem {...error} onClose={() => setError(null)} />}
        {commit && (
          <header>
            <strong>{commit.subject}</strong>
            <small>{[commit.author, when(commit.time), commit.id.slice(0, 10)].join(" · ")}</small>
            <Changes
              list={changes}
              isChosen={(change) => change.path === chosen?.path}
              onPick={(change) => pick(change, { of: "commit", commit: commit.id })}
            />
          </header>
        )}
        {chosen ? (
          <Comparison
            key={`${chosen.path} ${JSON.stringify(chosen.side)}`}
            project={project}
            chosen={chosen}
            version={version}
            onOpen={onOpen}
          />
        ) : (
          !commit && <p className="card soft">{text("git.choose")}</p>
        )}
      </div>
    </section>
  );
}

type ChangesProps = {
  list: FileChange[];
  isChosen: (change: FileChange) => boolean;
  onPick: (change: FileChange) => void;
};

function Changes({ list, isChosen, onPick }: ChangesProps) {
  return (
    <ul className="list">
      {list.map((change) => (
        <li key={change.path}>
          <button
            type="button"
            aria-current={isChosen(change) || undefined}
            title={change.path}
            onClick={() => onPick(change)}
          >
            <span>{change.path}</span>
            <small>{text(`git.${change.kind}`)}</small>
          </button>
        </li>
      ))}
    </ul>
  );
}

type ComparisonProps = { project: string; chosen: Chosen; version: number; onOpen: (path: string) => void };

// The old comparison stays visible until the new one is there, so a refresh does not flicker.
function Comparison({ project, chosen: { path, side }, version, onOpen }: ComparisonProps) {
  const [patch, setPatch] = useState<{ patch: string; cut: boolean } | null>(null);
  const [error, setError] = useState<ErrorInfo | null>(null);
  useEffect(() => {
    let current = true;
    ask("git_diff", { method: "git_diff", project, path, side }).then(
      (answer) => {
        if (!current) return;
        setPatch(answer);
        setError(null);
      },
      (problem) => current && setError(toError(problem)),
    );
    return () => {
      current = false;
    };
  }, [project, path, version]);
  const lines = useMemo(() => linesOf(patch?.patch ?? ""), [patch]);
  return (
    <>
      <div className="row head">
        <span className="path" title={path}>
          {path}
        </span>
        <button type="button" className="quiet" onClick={() => onOpen(path)}>
          {text("git.open")}
        </button>
      </div>
      {error && <Problem {...error} />}
      {patch && lines.length === 0 && (
        <p className="soft note">{text(isBinary(patch.patch) ? "git.binary" : "git.same")}</p>
      )}
      <div className="patch">
        {lines.slice(0, LINES).map((line, at) => (
          <div key={at} className={line.kind}>
            <span aria-hidden="true">{line.old ?? line.now ?? ""}</span>
            {(line.kind !== "place" || line.text) && (
              <code>
                {line.kind === "added" ? "+ " : line.kind === "removed" ? "− " : "  "}
                {line.text}
              </code>
            )}
          </div>
        ))}
      </div>
      {(patch?.cut || lines.length > LINES) && <p className="soft note">{text("git.cut")}</p>}
    </>
  );
}

const when = (time: number) =>
  new Intl.DateTimeFormat(language, { dateStyle: "medium", timeStyle: "short" }).format(time * 1000);
