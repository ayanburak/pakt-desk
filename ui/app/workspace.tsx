/**
 * file: ui/app/workspace.tsx
 * importable: yes
 *
 * description: An open project with its files on the left, tabs in the middle and the lead conversation on the right.
 */

import { useCallback, useEffect, useRef, useState } from "react";
import { useDecisions } from "../features/decision/decisions";
import { DecisionsView } from "../features/decision/view";
import type { Selection } from "../features/document/editor";
import { DocumentList, useDocuments } from "../features/document/list";
import { forgetPlace } from "../features/document/places";
import { DocumentView } from "../features/document/view";
import { GitView } from "../features/git/view";
import { Conversation } from "../features/session/conversation";
import { Question, type Spot } from "../features/session/question";
import { type Quote, withQuote } from "../features/session/quote";
import { useSessions } from "../features/session/sessions";
import { StartSession } from "../features/session/start";
import { isChanged, type Work } from "../features/setup/setup";
import { SetupView } from "../features/setup/view";
import type { ErrorInfo, Project } from "../shared/contract";
import { type Listen, openAddress, toError } from "../shared/core";
import { FollowLink } from "../shared/markdown";
import { useMemory } from "../shared/memory";
import { Problem } from "../shared/problem";
import { Split } from "../shared/split";
import { text } from "../shared/text";
import { goalOf } from "./links";
import { DECISIONS, GIT, SETUP, Tabs } from "./tabs";
import { SessionTree } from "./tree";

type Aside = { quote: Quote | null; spot: Spot | null; session: string | null };

// Below these widths a panel leaves its place, first the sidebar and then the conversation.
const NARROW = "(max-width: 1000px)";
const SMALL = "(max-width: 720px)";

/** Shows a trusted project. */
export function Workspace({ project, listen, onClose }: { project: Project; listen: Listen; onClose: () => void }) {
  const { list, models, error, dismiss, attach, act, start } = useSessions(project.id, listen);
  const documents = useDocuments(project.id, listen);
  const decisions = useDecisions(project.id, listen);
  const [tabs, setTabs] = useMemory<string[]>(`tabs:${project.id}`, []);
  const [front, setFront] = useMemory<string | null>(`tab:${project.id}`, null);
  const [unsaved, setUnsaved] = useState<Record<string, boolean>>({});
  const [work, setWork] = useState<Work | null>(null);
  const [picked, setPicked] = useState<string | null>(null);
  const [creating, setCreating] = useState(false);
  const [quote, setQuote] = useState<Quote | null>(null);
  const [aside, setAside] = useState<Aside | null>(null);
  const [linkError, setLinkError] = useState<ErrorInfo | null>(null);
  const [navWidth, setNavWidth] = useMemory("width:nav", 230);
  const [talkWidth, setTalkWidth] = useMemory("width:talk", 420);
  const [showNav, setShowNav] = usePanel(NARROW);
  const [showTalk, setShowTalk] = usePanel(SMALL);

  const current = front !== null && tabs.includes(front) ? front : (tabs[0] ?? null);
  const open = (tab: string) => {
    if (!tabs.includes(tab)) setTabs([...tabs, tab]);
    setFront(tab);
  };
  // Unsaved text stays as a draft, so a closed tab never costs work.
  const shut = (tab: string) => {
    const at = tabs.indexOf(tab);
    const rest = tabs.filter((other) => other !== tab);
    setTabs(rest);
    if (tab === current) setFront(rest[Math.min(at, rest.length - 1)] ?? null);
    // The view keeps its place while it leaves the screen, which happens after this.
    setTimeout(() => forgetPlace({ project: project.id, path: tab }));
  };
  const keys = useRef({ current, shut });
  keys.current = { current, shut };
  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if (!(event.ctrlKey || event.metaKey) || event.shiftKey || event.key.toLowerCase() !== "w") return;
      event.preventDefault();
      if (keys.current.current !== null) keys.current.shut(keys.current.current);
    };
    addEventListener("keydown", onKeyDown);
    return () => removeEventListener("keydown", onKeyDown);
  }, []);

  const leads = list.filter((session) => session.kind === "lead");
  const questions = list.filter((session) => session.kind === "question");
  // The most recent session opens first, so a returning user continues where work stopped.
  const chosen = creating ? null : (picked ?? leads[0]?.id ?? null);
  const model = chosen ? models[chosen] : undefined;
  const missing = [chosen, aside?.session].find((id) => id && !models[id]) ?? null;
  useEffect(() => {
    if (missing) void attach(missing);
  }, [missing, attach]);

  const pick = (session: string) => {
    setPicked(session);
    setCreating(false);
    setShowTalk(true);
  };
  const onDirty = useCallback(
    (path: string, dirty: boolean) => setUnsaved((all) => (all[path] === dirty ? all : { ...all, [path]: dirty })),
    [],
  );
  const passage = (selection: Selection): Quote => ({ path: current ?? "", text: selection.text });
  const follow = (target: string, from: string | null) => {
    const goal = goalOf(target, project.path, from);
    if (goal.to === "document") open(goal.path);
    else if (goal.to === "browser") openAddress(goal.address).catch((problem) => setLinkError(toError(problem)));
    else setLinkError({ code: "link_unsupported", detail: target, retry: false });
  };
  // A passage goes to an agent that speaks with the user, never to a helper that happens to be open.
  const hand = (passage: Quote) => {
    setQuote(passage);
    if (lead && chosen !== lead.id && !creating) setPicked(lead.id);
    setShowTalk(true);
  };
  const waiting = decisions.list.filter((ruling) => ruling.state === "proposed").length;
  // A side question uses the account of the lead conversation, which the user already chose.
  const lead = leads.find((session) => session.id === chosen) ?? leads[0];
  const asked = list.find((session) => session.id === aside?.session) ?? lead;
  const askedTool = asked?.tool ?? "codex";
  const askAside = async (question: string) => {
    const session = await start({
      tool: askedTool,
      account: asked?.account ?? null,
      approvals: "ask_first",
      kind: "question",
      origin: aside?.quote?.path ?? null,
      first: withQuote(aside?.quote ?? null, question),
    });
    if (session) setAside((now) => now && { ...now, session });
  };
  const close = async () => {
    if (await act({ method: "close_project", project: project.id })) onClose();
  };

  const problem = error ?? documents.error ?? decisions.error ?? linkError;
  const forget = () => {
    dismiss();
    documents.dismiss();
    decisions.dismiss();
    setLinkError(null);
  };
  const columns = [showNav && `${navWidth}px 1px`, "minmax(0, 1fr)", showTalk && `1px ${talkWidth}px`]
    .filter(Boolean)
    .join(" ");

  return (
    <FollowLink value={(target) => follow(target, null)}>
      <header className="bar">
        <button type="button" className="quiet" aria-pressed={showNav} onClick={() => setShowNav(!showNav)}>
          {text("layout.documents")}
        </button>
        <strong title={project.path}>{project.name}</strong>
        <button type="button" className="quiet" aria-pressed={showTalk} onClick={() => setShowTalk(!showTalk)}>
          {text("layout.conversation")}
        </button>
      </header>
      {problem && <Problem {...problem} onClose={forget} />}
      <div className="workspace" style={{ gridTemplateColumns: columns }}>
        {showNav && (
          <>
            <nav aria-label={project.name}>
              <button type="button" aria-pressed={current === GIT} onClick={() => open(GIT)}>
                {text("git.title")}
              </button>
              <button type="button" aria-pressed={current === DECISIONS} onClick={() => open(DECISIONS)}>
                {waiting > 0 ? text("decisions.waiting", { count: String(waiting) }) : text("decisions.title")}
              </button>
              <button type="button" aria-pressed={current === SETUP} onClick={() => open(SETUP)}>
                {text("setup.title")}
              </button>
              <h2>{text("documents.title")}</h2>
              {documents.list && (
                <DocumentList list={documents.list} current={current} unsaved={unsaved} onOpen={open} />
              )}
              <h2>{text("sessions.title")}</h2>
              <SessionTree
                list={leads}
                all={list}
                current={chosen}
                stateOf={(s) => models[s.id]?.state ?? s.state}
                onPick={pick}
                onStop={(session) => void act({ method: "stop", session })}
              />
              <button
                type="button"
                onClick={() => {
                  setCreating(true);
                  setShowTalk(true);
                }}
              >
                {text("sessions.new")}
              </button>
              {questions.length > 0 && (
                <>
                  <h2>{text("questions.title")}</h2>
                  <SessionTree
                    list={questions}
                    current={aside?.session ?? null}
                    stateOf={(s) => models[s.id]?.state ?? s.state}
                    onPick={(session) => setAside({ quote: null, spot: { x: navWidth + 24, y: 80 }, session })}
                  />
                </>
              )}
              <button type="button" className="quiet last" onClick={() => void close()}>
                {text("sessions.close")}
              </button>
            </nav>
            <Split
              label={text("layout.sidebarWidth")}
              width={navWidth}
              min={160}
              max={480}
              side="left"
              onWidth={setNavWidth}
            />
          </>
        )}
        <main>
          {tabs.length > 0 && (
            <Tabs
              tabs={tabs}
              current={current}
              unsaved={{ ...unsaved, [SETUP]: isChanged(work) }}
              onPick={setFront}
              onClose={shut}
            />
          )}
          {current === GIT ? (
            <GitView project={project.id} listen={listen} onOpen={open} />
          ) : current === DECISIONS ? (
            <DecisionsView
              list={decisions.list}
              edits={decisions.edits}
              onEdit={decisions.edit}
              onSettle={decisions.settle}
              onOpen={open}
              onSource={pick}
            />
          ) : current === SETUP ? (
            <SetupView project={project.id} listen={listen} work={work} onWork={setWork} />
          ) : current ? (
            <DocumentView
              key={current}
              project={project.id}
              path={current}
              listen={listen}
              onDirty={onDirty}
              onAsk={(selection) => setAside({ quote: passage(selection), spot: selection, session: null })}
              onSend={(selection) => hand(passage(selection))}
              onFollow={(target) => follow(target, current)}
            />
          ) : (
            <p className="card soft">{text(documents.list?.length === 0 ? "documents.empty" : "documents.choose")}</p>
          )}
        </main>
        {showTalk && (
          <>
            <Split
              label={text("layout.conversationWidth")}
              width={talkWidth}
              min={300}
              max={800}
              side="right"
              onWidth={setTalkWidth}
            />
            <aside aria-label={text("chat.label")}>
              {model ? (
                <Conversation
                  key={model.session}
                  model={model}
                  act={act}
                  about={list.find((session) => session.id === model.session)}
                  quote={quote}
                  onQuoteUsed={() => setQuote(null)}
                  onOpen={pick}
                />
              ) : (
                !chosen && (
                  <>
                    {quote && <p className="problem">{text("quote.none")}</p>}
                    <StartSession
                      first={leads.length === 0}
                      onStart={async (account, askFirst) => {
                        const session = await start({
                          tool: account.tool,
                          account: account.id,
                          approvals: askFirst ? "ask_first" : "tool_settings",
                          kind: "lead",
                          origin: null,
                          first: null,
                        });
                        if (session) pick(session);
                      }}
                    />
                  </>
                )
              )}
            </aside>
          </>
        )}
      </div>
      {aside && (
        <Question
          key={aside.session && !aside.quote ? aside.session : aside.quote?.text}
          quote={aside.quote}
          spot={aside.spot}
          tool={askedTool}
          model={(aside.session && models[aside.session]) || null}
          waiting={aside.session !== null}
          act={act}
          onAsk={askAside}
          onHand={(answer) => {
            hand({ path: null, text: answer });
            setAside(null);
          }}
          onClose={() => setAside(null)}
        />
      )}
    </FollowLink>
  );
}

// A panel hides when the window becomes too narrow for it and returns with the space.
function usePanel(query: string): [boolean, (shown: boolean) => void] {
  const [shown, setShown] = useState(() => !matchMedia(query).matches);
  useEffect(() => {
    const watcher = matchMedia(query);
    const onChange = () => setShown(!watcher.matches);
    watcher.addEventListener("change", onChange);
    return () => watcher.removeEventListener("change", onChange);
  }, [query]);
  return [shown, setShown];
}
