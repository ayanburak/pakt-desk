/**
 * file: ui/app/workspace.tsx
 * importable: yes
 *
 * description: An open project with its documents on the left, the text in the middle and the lead conversation on the right.
 */

import { useCallback, useEffect, useState } from "react";
import type { Selection } from "../features/document/editor";
import { DocumentList, useDocuments } from "../features/document/list";
import { DocumentView } from "../features/document/view";
import { Conversation } from "../features/session/conversation";
import { Question, type Spot } from "../features/session/question";
import { type Quote, withQuote } from "../features/session/quote";
import { useSessions } from "../features/session/sessions";
import { StartSession } from "../features/session/start";
import type { ErrorInfo, Project, Session } from "../shared/contract";
import { type Listen, openAddress, toError } from "../shared/core";
import { FollowLink } from "../shared/markdown";
import { useMemory } from "../shared/memory";
import { Problem } from "../shared/problem";
import { Split } from "../shared/split";
import { text } from "../shared/text";
import { goalOf } from "./links";

type Aside = { quote: Quote | null; spot: Spot | null; session: string | null };

// Below these widths a panel leaves its place, first the sidebar and then the conversation.
const NARROW = "(max-width: 1000px)";
const SMALL = "(max-width: 720px)";

/** Shows a trusted project. */
export function Workspace({ project, listen, onClose }: { project: Project; listen: Listen; onClose: () => void }) {
  const { list, models, error, dismiss, attach, act, start } = useSessions(project.id, listen);
  const documents = useDocuments(project.id, listen);
  const [current, setCurrent] = useMemory<string | null>(`document:${project.id}`, null);
  const [unsaved, setUnsaved] = useState<Record<string, boolean>>({});
  const [picked, setPicked] = useState<string | null>(null);
  const [creating, setCreating] = useState(false);
  const [quote, setQuote] = useState<Quote | null>(null);
  const [aside, setAside] = useState<Aside | null>(null);
  const [linkError, setLinkError] = useState<ErrorInfo | null>(null);
  const [navWidth, setNavWidth] = useMemory("width:nav", 230);
  const [talkWidth, setTalkWidth] = useMemory("width:talk", 420);
  const [showNav, setShowNav] = usePanel(NARROW);
  const [showTalk, setShowTalk] = usePanel(SMALL);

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
    if (goal.to === "document") setCurrent(goal.path);
    else if (goal.to === "browser") openAddress(goal.address).catch((problem) => setLinkError(toError(problem)));
    else setLinkError({ code: "link_unsupported", detail: target, retry: false });
  };
  const askAside = async (question: string) => {
    const session = await start({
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

  const problem = error ?? documents.error ?? linkError;
  const forget = () => {
    dismiss();
    documents.dismiss();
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
              <h2>{text("documents.title")}</h2>
              {documents.list && (
                <DocumentList list={documents.list} current={current} unsaved={unsaved} onOpen={setCurrent} />
              )}
              <h2>{text("sessions.title")}</h2>
              <SessionList
                list={leads}
                current={chosen}
                stateOf={(s) => models[s.id]?.state ?? s.state}
                onPick={pick}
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
                  <SessionList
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
          {current ? (
            <DocumentView
              key={current}
              project={project.id}
              path={current}
              listen={listen}
              onDirty={onDirty}
              onAsk={(selection) => setAside({ quote: passage(selection), spot: selection, session: null })}
              onSend={(selection) => {
                setQuote(passage(selection));
                setShowTalk(true);
              }}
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
                  quote={quote}
                  onQuoteUsed={() => setQuote(null)}
                />
              ) : (
                !chosen && (
                  <>
                    {quote && <p className="problem">{text("quote.none")}</p>}
                    <StartSession
                      first={leads.length === 0}
                      onStart={async (askFirst) => {
                        const session = await start({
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
          model={(aside.session && models[aside.session]) || null}
          waiting={aside.session !== null}
          act={act}
          onAsk={askAside}
          onClose={() => setAside(null)}
        />
      )}
    </FollowLink>
  );
}

type SessionListProps = {
  list: Session[];
  current: string | null;
  stateOf: (session: Session) => Session["state"];
  onPick: (session: string) => void;
};

function SessionList({ list, current, stateOf, onPick }: SessionListProps) {
  return (
    <ul className="list">
      {list.map((session) => (
        <li key={session.id}>
          <button type="button" aria-current={session.id === current || undefined} onClick={() => onPick(session.id)}>
            <span>{session.title || text("sessions.untitled")}</span>
            <small>{session.origin ?? text(`state.${stateOf(session)}`)}</small>
          </button>
        </li>
      ))}
    </ul>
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
