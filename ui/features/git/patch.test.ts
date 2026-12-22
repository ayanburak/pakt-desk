import { expect, test } from "vitest";
import { isBinary, linesOf } from "./patch";

test("lines get their numbers and a removed line may look like a header", () => {
  const patch = [
    "diff --git a/x b/x",
    "--- a/x",
    "+++ b/x",
    "@@ -3,3 +3,2 @@ part",
    " same",
    "--- old",
    "-gone",
    "+new",
    "\\ No newline at end of file",
    "",
  ].join("\n");
  expect(linesOf(patch)).toEqual([
    { kind: "place", text: "part", old: null, now: null },
    { kind: "same", text: "same", old: 3, now: 3 },
    { kind: "removed", text: "-- old", old: 4, now: null },
    { kind: "removed", text: "gone", old: 5, now: null },
    { kind: "added", text: "new", old: null, now: 4 },
  ]);
});

test("a binary file is recognised", () => {
  expect(isBinary("diff --git a/x b/x\nBinary files a/x and b/x differ\n")).toBe(true);
  expect(isBinary("@@ -1 +1 @@\n-a\n+Binary files a and b differ\n")).toBe(false);
});
