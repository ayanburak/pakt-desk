import { expect, test } from "vitest";
import type { Change, Entry } from "../../shared/contract";
import { apply, begin } from "./model";

const answer = (text: string): Entry => ({ id: "a", body: { kind: "agent", text, finished: false } });
const start = () =>
  begin(
    "s",
    {
      type: "attached",
      cursor: { stream: "x", seq: 5 },
      view: { state: "working", entries: [answer("Hel")], leftovers: [], fill: null },
      missed: [],
    },
    null,
  );
const event = (seq: number, change: Change, session = "s") => ({ session, seq, change });

test("text grows in order and older events are ignored", () => {
  const model = apply(start(), [
    event(5, { type: "text", entry: "a", text: "Hel" }),
    event(6, { type: "text", entry: "a", text: "lo" }),
  ]);
  expect(model.entries).toEqual([answer("Hello")]);
  expect(model.cursor.seq).toBe(6);
});

test("a gap marks the model as broken and changes nothing after it", () => {
  const model = apply(start(), [event(7, { type: "state", state: "ready" })]);
  expect([model.broken, model.state, model.cursor.seq]).toEqual([true, "working", 5]);
});

test("a return without a view continues the old model", () => {
  const broken = apply(start(), [event(0, { type: "lost" })]);
  const missed = [event(6, { type: "state", state: "ready" })];
  const model = begin("s", { type: "attached", cursor: { stream: "x", seq: 6 }, view: null, missed }, broken);
  expect([model.broken, model.state]).toEqual([false, "ready"]);
});

test("events of another session are left out", () => {
  expect(apply(start(), [event(6, { type: "state", state: "ready" }, "other")]).state).toBe("working");
});

test("a tool that is ready disappears from the list", () => {
  const model = apply(start(), [
    event(6, { type: "tool", name: "a", status: "starting", detail: null }),
    event(7, { type: "tool", name: "b", status: "failed", detail: "x" }),
    event(8, { type: "tool", name: "a", status: "ready", detail: null }),
  ]);
  expect(model.tools).toEqual([{ name: "b", failed: true }]);
});
