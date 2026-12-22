import { act, cleanup, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { Change, Document, Entry, Event, Request, Response, SessionState } from "../shared/contract";
import { text } from "../shared/text";

// A core in a few lines. The real one is covered by tests/flow.rs.
const core = vi.hoisted(() => ({
  send: (_: Event[]) => {},
  lose: () => {},
  requests: [] as Request[],
  answer: (_: Request): Response | undefined => undefined,
}));
vi.mock("../shared/core", () => ({
  connect: async (onEvents: typeof core.send, onLost: typeof core.lose) => {
    core.send = onEvents;
    core.lose = onLost;
  },
  startFolder: async () => "/work/notes",
  chooseFolder: async () => null,
  ask: async (_: string, request: Request) => {
    core.requests.push(request);
    return core.answer(request) ?? { type: "done" };
  },
  toError: (value: unknown) => value,
}));
const { App } = await import("./app");

const project = { id: "p", path: "/work/notes", name: "notes" };
let state: SessionState;
let entries: Entry[];
let trusted: boolean;
let seq: number;
let documents: Document[];

const tell = (change: Change) => act(async () => core.send([{ about: "session", session: "s", seq: ++seq, change }]));
const click = (name: Parameters<typeof text>[0]) => userEvent.click(screen.getByRole("button", { name: text(name) }));

beforeEach(() => {
  [state, entries, trusted, seq] = ["ready", [], false, 0];
  core.requests = [];
  documents = [];
  core.answer = (request) => {
    if (request.method === "recent_projects") return { type: "projects", projects: [project] };
    if (request.method === "open_project") return { type: "project", project, trusted };
    if (request.method === "list_sessions")
      return { type: "sessions", sessions: [{ id: "s", title: "Plan", state, kind: "lead", origin: null }] };
    if (request.method === "list_documents") return { type: "documents", documents };
    if (request.method === "attach") {
      return { type: "attached", cursor: { stream: "x", seq }, view: { state, entries, leftovers: [] }, missed: [] };
    }
    return undefined;
  };
  localStorage.clear();
  vi.stubGlobal("matchMedia", () => ({ matches: false, addEventListener() {}, removeEventListener() {} }));
  vi.stubGlobal(
    "IntersectionObserver",
    class {
      observe() {}
      disconnect() {}
    },
  );
});
afterEach(cleanup);

async function openProject() {
  trusted = true;
  render(<App />);
  await screen.findByRole("textbox");
}

test("the project opens only after the user trusts it", async () => {
  render(<App />);
  await screen.findByText(text("trust.title"));
  expect(core.requests.some((r) => r.method === "attach" || r.method === "list_sessions")).toBe(false);
  await click("trust.accept");
  await screen.findByRole("textbox");
  expect(core.requests).toContainEqual({ method: "trust_project", project: "p" });
});

test("a message is sent with enter and its answer grows", async () => {
  await openProject();
  await userEvent.type(screen.getByRole("textbox"), "one{Shift>}{Enter}{/Shift}two{Enter}");
  expect(core.requests).toContainEqual({ method: "send", session: "s", text: "one\ntwo" });
  expect(screen.getByRole("textbox")).toHaveProperty("value", "");
  await tell({ type: "entry", entry: { id: "a", body: { kind: "agent", text: "", finished: false } } });
  await tell({ type: "text", entry: "a", text: "Hello " });
  await tell({ type: "text", entry: "a", text: "there" });
  expect(screen.getByText("Hello there")).toBeTruthy();
});

test("a refused message stays in the field", async () => {
  await openProject();
  const usual = core.answer;
  core.answer = (request) => {
    if (request.method === "send") throw { code: "storage_failed", detail: "disk full", retry: true };
    return usual(request);
  };
  await userEvent.type(screen.getByRole("textbox"), "keep me{Enter}");
  expect(screen.getByRole("textbox")).toHaveProperty("value", "keep me");
  expect(screen.getByRole("alert").textContent).toContain(text("error.storage_failed"));
});

test("a request shows the exact command and sends the answer", async () => {
  await openProject();
  await tell({ type: "state", state: "awaiting_approval" });
  const operation = { type: "command", command: "rm -r build", folder: "/work/notes" } as const;
  await tell({
    type: "entry",
    entry: { id: "q", body: { kind: "approval", operation, reason: null, decision: null } },
  });
  expect(screen.getByText("rm -r build")).toBeTruthy();
  await click("approval.decline");
  expect(core.requests).toContainEqual({ method: "answer", session: "s", entry: "q", accept: false });
});

test("leftover commands are shown and ended on request", async () => {
  await openProject();
  await tell({ type: "leftovers", leftovers: [{ pid: 7, command: "sleep 60" }] });
  expect(screen.getByText("sleep 60")).toBeTruthy();
  await click("leftovers.end");
  expect(core.requests).toContainEqual({ method: "terminate", session: "s" });
});

test("a lost core leads back to the same project", async () => {
  await openProject();
  await act(async () => core.lose());
  trusted = false;
  await click("core.again");
  await screen.findByText(text("trust.title"));
  expect(core.requests.findLast((r) => r.method === "open_project")).toEqual({
    method: "open_project",
    path: "/work/notes",
  });
});

test("only the end of a long conversation is drawn", async () => {
  entries = Array.from({ length: 10_000 }, (_, n) => ({
    id: `${n}`,
    body: { kind: "agent", text: `message ${n}`, finished: true },
  }));
  await openProject();
  expect(screen.getAllByText("message 9999").length).toBeGreaterThan(0);
  expect(document.querySelectorAll(".theirs").length).toBeLessThanOrEqual(80);
});

test("the documents of the project appear and follow changes on disk", async () => {
  documents = [{ path: "docs/plan.md", draft: true }];
  await openProject();
  expect(core.requests).toContainEqual({ method: "watch_documents", project: "p" });
  await userEvent.click(await screen.findByRole("button", { name: "docs" }));
  expect(screen.getByTitle("docs/plan.md").textContent).toContain(text("documents.unsaved"));
  documents = [{ path: "docs/other.md", draft: false }];
  await act(async () => core.send([{ about: "documents", project: "p" }]));
  await screen.findByTitle("docs/other.md");
  expect(screen.queryByTitle("docs/plan.md")).toBeNull();
});

test("a side question opens beside the lead conversation", async () => {
  await openProject();
  const usual = core.answer;
  const question = { id: "q", title: "Why?", state, kind: "question", origin: "docs/plan.md" } as const;
  core.answer = (request) => {
    if (request.method === "list_sessions") return { type: "sessions", sessions: [question] };
    return usual(request);
  };
  await tell({ type: "state", state: "working" });
  await userEvent.click(await screen.findByRole("button", { name: /Why\?/ }));
  const window = await screen.findByRole("dialog");
  expect(window.textContent).toContain(text("questions.note"));
  await userEvent.click(screen.getByRole("button", { name: text("questions.close") }));
  expect(screen.queryByRole("dialog")).toBeNull();
});
