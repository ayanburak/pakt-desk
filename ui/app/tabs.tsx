/**
 * file: ui/app/tabs.tsx
 * importable: yes
 *
 * description: The open files and views above the central area.
 */

import type { KeyboardEvent } from "react";
import { text } from "../shared/text";

/** The tab of the repository. No file path begins like this. */
export const GIT = "//git";

/** The tab of the project decisions. */
export const DECISIONS = "//decisions";

/** The tab of the accounts and tools. */
export const SETUP = "//setup";

type Props = {
  tabs: string[];
  current: string | null;
  unsaved: Record<string, boolean>;
  onPick: (tab: string) => void;
  onClose: (tab: string) => void;
};

const nameOf = (tab: string) => {
  if (tab === GIT) return "Git";
  if (tab === DECISIONS) return text("decisions.title");
  return tab === SETUP ? text("setup.title") : tab.slice(tab.lastIndexOf("/") + 1);
};

/** Shows the tabs. The arrow keys move between them and Delete closes one. */
export function Tabs({ tabs, current, unsaved, onPick, onClose }: Props) {
  // Two files with the same name are told apart by their folder.
  const names = tabs.map(nameOf);
  const folderOf = (tab: string) => tab.split("/").at(-2) ?? "";
  const onKeyDown = (event: KeyboardEvent, tab: string) => {
    const step = { ArrowLeft: -1, ArrowRight: 1 }[event.key];
    if (event.key === "Delete") onClose(tab);
    if (!step) return;
    const next = tabs[(tabs.indexOf(tab) + step + tabs.length) % tabs.length] as string;
    onPick(next);
    const row = event.currentTarget.closest('[role="tablist"]');
    row?.querySelectorAll<HTMLElement>('[role="tab"]')[tabs.indexOf(next)]?.focus();
  };
  return (
    <div className="tabs" role="tablist" aria-label={text("tabs.label")}>
      {tabs.map((tab, at) => (
        <div key={tab} className={tab === current ? "tab current" : "tab"} role="presentation">
          <button
            type="button"
            role="tab"
            aria-selected={tab === current}
            tabIndex={tab === current ? 0 : -1}
            onClick={() => onPick(tab)}
            onAuxClick={(event) => event.button === 1 && onClose(tab)}
            onKeyDown={(event) => onKeyDown(event, tab)}
          >
            {names[at]}
            {names.indexOf(names[at] as string) !== names.lastIndexOf(names[at] as string) && (
              <small> {folderOf(tab)}</small>
            )}
            {unsaved[tab] && <small> {text("tabs.unsaved")}</small>}
          </button>
          <button
            type="button"
            className="close"
            tabIndex={-1}
            title={text("tabs.close")}
            aria-label={text("tabs.closeNamed", { name: names[at] as string })}
            onClick={() => onClose(tab)}
          >
            ×
          </button>
        </div>
      ))}
    </div>
  );
}
