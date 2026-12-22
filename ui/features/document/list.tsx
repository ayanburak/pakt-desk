/**
 * file: ui/features/document/list.tsx
 * importable: yes
 *
 * description: The files of a project as a folder tree.
 */

import { useEffect, useMemo, useState } from "react";
import { calm } from "../../shared/calm";
import type { Document, ErrorInfo } from "../../shared/contract";
import { ask, type Listen, toError } from "../../shared/core";
import { text } from "../../shared/text";

type Folder = { path: string; name: string; folders: Folder[]; files: Document[] };

/** Follows the files of a project. The list is missing until the first answer. */
export function useDocuments(project: string, listen: Listen) {
  const [list, setList] = useState<Document[] | null>(null);
  const [error, setError] = useState<ErrorInfo | null>(null);
  const refresh = useMemo(
    () =>
      calm(() =>
        ask("documents", { method: "list_documents", project })
          .then(({ documents }) => setList(documents))
          .catch((problem) => setError(toError(problem))),
      ),
    [project],
  );
  useEffect(() => {
    const stop = listen((events) => {
      if (events.some((event) => event.about === "documents" && event.project === project)) refresh();
    });
    // The watch begins before the first list, a change between the two is not missed.
    ask("done", { method: "watch_documents", project })
      .catch((problem) => setError(toError(problem)))
      .finally(refresh);
    return stop;
  }, [listen, refresh, project]);
  return { list, error, dismiss: () => setError(null) };
}

/** Arranges files by folder, folders first. */
export function treeOf(list: Document[]): Folder {
  const root: Folder = { path: "", name: "", folders: [], files: [] };
  const known = new Map([["", root]]);
  const folder = (path: string): Folder => {
    const found = known.get(path);
    if (found) return found;
    const cut = path.lastIndexOf("/");
    const made: Folder = { path, name: path.slice(cut + 1), folders: [], files: [] };
    known.set(path, made);
    folder(path.slice(0, Math.max(0, cut))).folders.push(made);
    return made;
  };
  for (const file of list) folder(file.path.slice(0, Math.max(0, file.path.lastIndexOf("/")))).files.push(file);
  return root;
}

type ListProps = {
  list: Document[];
  current: string | null;
  unsaved: Record<string, boolean>;
  onOpen: (path: string) => void;
};

/** Shows the tree. The contents of a closed folder are not drawn, large projects stay fast. */
export function DocumentList({ list, current, unsaved, onOpen }: ListProps) {
  const root = useMemo(() => treeOf(list), [list]);
  if (list.length === 0) return <p className="soft">{text("documents.empty")}</p>;
  return <Level folder={root} current={current} unsaved={unsaved} onOpen={onOpen} />;
}

function Level({ folder, ...rest }: { folder: Folder } & Omit<ListProps, "list">) {
  const { current, unsaved, onOpen } = rest;
  return (
    <ul className="list">
      {folder.folders.map((child) => (
        <li key={child.path}>
          <Branch folder={child} {...rest} />
        </li>
      ))}
      {folder.files.map(({ path, draft }) => (
        <li key={path}>
          <button type="button" aria-current={path === current || undefined} title={path} onClick={() => onOpen(path)}>
            <span>{path.slice(path.lastIndexOf("/") + 1)}</span>
            {(unsaved[path] ?? draft) && <small>{text("documents.unsaved")}</small>}
          </button>
        </li>
      ))}
    </ul>
  );
}

// A folder opens by itself when the current document lies in it.
function Branch({ folder, ...rest }: { folder: Folder } & Omit<ListProps, "list">) {
  const holds = rest.current?.startsWith(`${folder.path}/`) ?? false;
  const [open, setOpen] = useState(holds);
  useEffect(() => {
    if (holds) setOpen(true);
  }, [holds]);
  return (
    <>
      <button type="button" className="folder" aria-expanded={open} onClick={() => setOpen(!open)}>
        <span>{folder.name}</span>
      </button>
      {open && <Level folder={folder} {...rest} />}
    </>
  );
}
