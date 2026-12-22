import { expect, test } from "vitest";
import { goalOf } from "./links";

const root = "/work/notes";
test.each([
  ["https://example.org/a.md", null, { to: "browser", address: "https://example.org/a.md" }],
  ["plan.md#goals", "docs/a.md", { to: "document", path: "docs/plan.md" }],
  ["../read%20me.md", "docs/a.md", { to: "document", path: "read me.md" }],
  ["/work/notes/docs/plan.md:12", null, { to: "document", path: "docs/plan.md" }],
  ["../../secret.md", "docs/a.md", { to: "nowhere" }],
  ["/etc/plan.md", null, { to: "nowhere" }],
  ["javascript:alert(1)", null, { to: "nowhere" }],
  ["main.rs", null, { to: "nowhere" }],
])("%s from %s", (target, from, goal) => {
  expect(goalOf(target, root, from)).toEqual(goal);
});
