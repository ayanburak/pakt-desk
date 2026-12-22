import { expect, test } from "vitest";
import { withQuote } from "./quote";

test("the passage is quoted line by line after the message", () => {
  expect(withQuote({ path: "a.md", text: "one\n\n```\ntwo" }, "Why?")).toBe("Why?\n\n`a.md`\n\n> one\n>\n> ```\n> two");
  expect(withQuote(null, "Why?")).toBe("Why?");
});
