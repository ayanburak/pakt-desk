/**
 * file: ui/features/setup/setup.ts
 * importable: yes
 *
 * description: Follows what the accounts are configured with and prepares changes to their files.
 */

import { useCallback, useEffect, useMemo, useState } from "react";
import { calm } from "../../shared/calm";
import type { AccountSetup, ErrorInfo, Request, Resource, SetupFile } from "../../shared/contract";
import { ask, type Listen, toError } from "../../shared/core";

/** An open file with the text the user works on. With review the changes are shown before saving. */
export type Work = { file: SetupFile; text: string; review: boolean };

/** The workspace keeps the work, so a look at another tab does not cost it. */
export type Desk = { work: Work | null; onWork: (work: Work | null) => void };

/** Tells whether the text differs from the file on disk. */
export const isChanged = (work: Work | null) => work !== null && work.text !== (work.file.disk?.text ?? "");

/** Returns the setup of every account and the ways to change it. */
export function useSetup(project: string, listen: Listen, { work, onWork }: Desk) {
  const [accounts, setAccounts] = useState<AccountSetup[] | null>(null);
  const [error, setError] = useState<ErrorInfo | null>(null);

  const load = useCallback(async () => {
    try {
      setAccounts((await ask("setup", { method: "list_setup", project })).accounts);
    } catch (problem) {
      setError(toError(problem));
    }
  }, [project]);
  const refresh = useMemo(() => calm(load), [load]);
  useEffect(() => {
    void load();
    // The files of the accounts lie outside of the project and are not watched. They are read again
    // when the user returns from another program.
    addEventListener("focus", refresh);
    const stop = listen((events) => {
      if (events.some((event) => event.about === "documents" && event.project === project)) refresh();
    });
    return () => {
      removeEventListener("focus", refresh);
      stop();
    };
  }, [load, refresh, listen, project]);

  const begin = async (request: Request, review: boolean) => {
    try {
      const { file } = await ask("setup_file", request);
      setError(null);
      onWork({ file, text: file.text, review });
    } catch (problem) {
      setError(toError(problem));
    }
  };
  const save = async ({ file, text }: Work) => {
    try {
      const base = file.disk?.version ?? null;
      await ask("done", { method: "save_setup", project, path: file.path, text, base });
      setError(null);
      onWork(null);
    } catch (problem) {
      const failure = toError(problem);
      // The own text stays and is compared with the file as it is now.
      if (failure.code === "document_changed") {
        await ask("setup_file", { method: "open_setup", project, path: file.path }).then(
          (fresh) => onWork({ file: fresh.file, text, review: true }),
          () => {},
        );
      }
      setError(failure);
    }
    await load();
  };
  return {
    accounts,
    error,
    dismiss: () => setError(null),
    work,
    onWork,
    open: (path: string) => begin({ method: "open_setup", project, path }, false),
    turn: (account: string, { name, path }: Resource, on: boolean) =>
      begin({ method: "switch_setup", project, account, name, path, on }, true),
    save,
  };
}

/** Names the other accounts that use the same file. */
export const sharers = (all: AccountSetup[], own: AccountSetup, resource: Resource): string[] =>
  all
    .filter((other) => other !== own && resource.source && other.resources.some((r) => r.source === resource.source))
    .map((other) => other.account.name);
