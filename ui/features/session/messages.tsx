/**
 * file: ui/features/session/messages.tsx
 * importable: yes
 *
 * description: The scrolling conversation, which draws only the groups near the visible part.
 */

// NOTE: Trial 01 showed that ten thousand messages on the page stall scrolling. A group that
// leaves the screen keeps its last height, so the scroll bar stays honest. When a group above
// the reader changes its height, the position moves with it and the text under the eye stays.

import { memo, type RefObject, useEffect, useLayoutEffect, useRef, useState } from "react";
import type { Entry } from "../../shared/contract";
import { text } from "../../shared/text";
import { type OnAnswer, Step } from "./entry";

const GROUP = 40;
const GUESS = 90;
const NEAR = 1600;
// A reader this close to the end follows new text.
const END = 48;

/** Shows all entries and follows the end until the reader scrolls away. */
export function Messages({ entries, onAnswer }: { entries: Entry[]; onAnswer: OnAnswer }) {
  const box = useRef<HTMLDivElement>(null);
  const follow = useRef(true);
  const [away, setAway] = useState(false);
  const groups = Array.from({ length: Math.ceil(entries.length / GROUP) }, (_, n) =>
    entries.slice(n * GROUP, (n + 1) * GROUP),
  );

  const toEnd = () => {
    follow.current = true;
    if (box.current) box.current.scrollTop = box.current.scrollHeight;
  };
  // Every new form of the entries can change the height.
  useLayoutEffect(() => {
    if (follow.current) toEnd();
  }, [entries]);
  const onScroll = () => {
    const { scrollHeight, scrollTop, clientHeight } = box.current as HTMLDivElement;
    follow.current = scrollHeight - scrollTop - clientHeight < END;
    setAway(!follow.current);
  };

  return (
    <div className="messages">
      <div
        className="scroll"
        ref={box}
        onScroll={onScroll}
        role="log"
        aria-live="off"
        aria-label={text("chat.label")}
        // biome-ignore lint/a11y/noNoninteractiveTabindex: a scrolling area must be reachable by keyboard
        tabIndex={0}
      >
        {entries.length === 0 && <p className="empty">{text("chat.empty")}</p>}
        {groups.map((group, n) => (
          <Group
            key={group[0]?.id}
            entries={group}
            near={n >= groups.length - 2}
            box={box}
            follow={follow}
            onAnswer={onAnswer}
          />
        ))}
      </div>
      {away && (
        <button type="button" className="latest" onClick={toEnd}>
          {text("chat.latest")}
        </button>
      )}
      <Announcer entries={entries} />
    </div>
  );
}

type GroupProps = {
  entries: Entry[];
  near: boolean;
  box: RefObject<HTMLDivElement | null>;
  follow: RefObject<boolean>;
  onAnswer: OnAnswer;
};

// The slice is new on every event, so its content decides whether the group is drawn again.
const Group = memo(
  function Group({ entries, near, box, follow, onAnswer }: GroupProps) {
    const own = useRef<HTMLElement>(null);
    const [drawn, setDrawn] = useState(near);
    const height = useRef(entries.length * GUESS);

    useEffect(() => {
      const watcher = new IntersectionObserver(
        ([seen]) => {
          if (!seen) return;
          if (!seen.isIntersecting && own.current) height.current = own.current.offsetHeight;
          setDrawn(seen.isIntersecting);
        },
        { root: box.current, rootMargin: `${NEAR}px 0px` },
      );
      if (own.current) watcher.observe(own.current);
      return () => watcher.disconnect();
    }, [box]);

    useLayoutEffect(() => {
      const [scroll, group] = [box.current, own.current];
      if (!drawn || !scroll || !group) return;
      const shift = group.offsetHeight - height.current;
      const above = group.offsetTop - scroll.offsetTop + height.current <= scroll.scrollTop;
      height.current = group.offsetHeight;
      if (follow.current) scroll.scrollTop = scroll.scrollHeight;
      else if (above) scroll.scrollTop += shift;
    }, [drawn, box, follow]);

    return (
      <section ref={own} style={drawn ? undefined : { height: height.current }}>
        {drawn && entries.map((entry) => <Step key={entry.id} entry={entry} onAnswer={onAnswer} />)}
      </section>
    );
  },
  (a, b) =>
    a.onAnswer === b.onAnswer &&
    a.entries.length === b.entries.length &&
    a.entries.every((entry, n) => entry === b.entries[n]),
);

// A screen reader hears a finished answer once instead of every streamed word.
function Announcer({ entries }: { entries: Entry[] }) {
  const last = entries.findLast(({ body }) => body.kind === "agent" && body.finished);
  const first = useRef(last?.id);
  const news = last && last.id !== first.current && last.body.kind === "agent" ? last.body.text : "";
  return (
    <div className="hidden" aria-live="polite">
      {news}
    </div>
  );
}
