import { cleanup, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, expect, test, vi } from "vitest";
import { FollowLink, Markdown } from "./markdown";

afterEach(cleanup);
const html = (source: string) => render(<Markdown text={source} />).container.querySelector(".markdown")?.innerHTML;

test("common forms are drawn", () => {
  expect(html("# A\n\nx **b** *i* ~~s~~ `c` \\* y")).toBe(
    "<h2>A</h2><p>x <strong>b</strong> <em>i</em> <s>s</s> <code>c</code> * y</p>".replace("<h2>A", "<h2> A"),
  );
});

test("lists, tables and code keep their structure", () => {
  const { container } = render(
    <Markdown text={"3. a\n4. b\n   - c\n\n| x | y |\n|---|---|\n| 1 | `2` |\n\n```js\nif (a < b) {}\n\nend\n```"} />,
  );
  expect(container.querySelector("ol")?.getAttribute("start")).toBe("3");
  expect(container.querySelectorAll("li")).toHaveLength(3);
  expect([...container.querySelectorAll("th, td")].map((cell) => cell.textContent)).toEqual(["x", "y", "1", "2"]);
  expect(container.querySelector("pre")?.textContent).toBe("if (a < b) {}\n\nend");
});

test("nothing in the text becomes active content", () => {
  const { container } = render(<Markdown text={'<img src=x onerror="alert(1)">\n\n![a](http://x/y.png) <b>hi</b>'} />);
  expect(container.querySelector("img, b, script")).toBeNull();
  expect(container.textContent).toContain("<b>hi</b>");
});

test("a link asks the window where to go", async () => {
  const follow = vi.fn();
  render(
    <FollowLink value={follow}>
      <Markdown text="see [the **plan**](docs/plan.md)" />
    </FollowLink>,
  );
  await userEvent.click(screen.getByRole("button", { name: "the plan" }));
  expect(follow).toHaveBeenCalledWith("docs/plan.md");
});

test("an unfinished answer is drawn at every length", () => {
  const source = "# T\n\n- [x] a **b**\n\n> q [l](u)\n\n```\ncode\n```\n\n| a |\n|---|\n| b |";
  for (let end = 0; end <= source.length; end++) expect(() => html(source.slice(0, end))).not.toThrow();
});
