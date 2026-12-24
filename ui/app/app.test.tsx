import { act, cleanup, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type {
  Account,
  AccountSetup,
  Change,
  Document,
  Entry,
  Event,
  QuotaPolicy,
  Request,
  Response,
  Ruling,
  Session,
  SessionState,
  SetupFile,
} from "../shared/contract";
import { text } from "../shared/text";

// A core in a few lines. The real one is covered by tests/flow.rs.
const core = vi.hoisted(() => ({
  send: (_: Event[]) => {},
  lose: () => {},
  requests: [] as Request[],
  answer: (_: Request): Response | undefined => undefined,
  /** Codes that the next connections fail with. */
  refuse: [] as string[],
  renewed: [] as boolean[],
  renewal: Promise.resolve(),
  mayClose: async () => true,
}));
vi.mock("../shared/core", () => ({
  connect: async (onEvents: typeof core.send, onLost: typeof core.lose) => {
    const code = core.refuse.shift();
    if (code) throw { code, detail: "", retry: false };
    core.send = onEvents;
    core.lose = onLost;
  },
  renew: (stop: boolean) => {
    core.renewed.push(stop);
    return core.renewal;
  },
  beforeClose: (mayClose: typeof core.mayClose) => {
    core.mayClose = mayClose;
    return () => {};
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
let policy: QuotaPolicy;
let entries: Entry[];
let trusted: boolean;
let seq: number;
let documents: Document[];
let decisions: Ruling[];
const lead = (): Session => ({
  id: "s",
  tool: "codex",
  account: null,
  title: "Plan",
  state,
  kind: "lead",
  origin: null,
  parent: null,
  policy,
});

const tell = (change: Change) => act(async () => core.send([{ about: "session", session: "s", seq: ++seq, change }]));
const click = (name: Parameters<typeof text>[0]) => userEvent.click(screen.getByRole("button", { name: text(name) }));

beforeEach(() => {
  [state, entries, trusted, seq] = ["ready", [], false, 0];
  core.requests = [];
  [core.refuse, core.renewed, core.renewal] = [[], [], Promise.resolve()];
  documents = [];
  decisions = [];
  policy = { when: "ask" };
  core.answer = (request) => {
    if (request.method === "recent_projects") return { type: "projects", projects: [project] };
    if (request.method === "open_project") return { type: "project", project, trusted };
    if (request.method === "list_sessions") return { type: "sessions", sessions: [lead()] };
    if (request.method === "list_active") return { type: "sessions", sessions: state === "working" ? [lead()] : [] };
    if (request.method === "list_accounts") return { type: "accounts", accounts: [], found: [] };
    if (request.method === "list_decisions") return { type: "decisions", decisions };
    if (request.method === "git_status") return { type: "git_status", status: null };
    if (request.method === "list_documents") return { type: "documents", documents };
    if (request.method === "attach") {
      return {
        type: "attached",
        cursor: { stream: "x", seq },
        view: { state, entries, leftovers: [], fill: null },
        missed: [],
      };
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

test("a running job can be stopped from its step", async () => {
  await openProject();
  const body = { kind: "command", command: "make", output: "", progress: "running", exit_code: null } as const;
  await tell({ type: "entry", entry: { id: "plain", body } });
  expect(screen.queryByRole("button", { name: text("job.stop") })).toBeNull();
  await tell({ type: "entry", entry: { id: "own", body, job: "j1" } });
  await click("job.stop");
  expect(core.requests).toContainEqual({ method: "stop_job", session: "s", job: "j1" });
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
  const question = { ...lead(), id: "q", tool: "claude", title: "Why?", kind: "question" } as const;
  core.answer = (request) => {
    if (request.method === "list_sessions") return { type: "sessions", sessions: [question] };
    return usual(request);
  };
  await tell({ type: "state", state: "working" });
  await userEvent.click(await screen.findByRole("button", { name: /Why\?/ }));
  const window = await screen.findByRole("dialog");
  expect(window.textContent).toContain(text("questions.note", { tool: "Claude Code" }));
  await userEvent.click(screen.getByRole("button", { name: text("questions.close") }));
  expect(screen.queryByRole("dialog")).toBeNull();
});

test("the answer to a side question reaches the lead agent only when the user passes it on", async () => {
  await openProject();
  const usual = core.answer;
  const question = { ...lead(), id: "q", title: "Why?", kind: "question" } as const;
  entries = [{ id: "a", body: { kind: "agent", text: "Because.", finished: true } }];
  core.answer = (request) => {
    if (request.method === "list_sessions") return { type: "sessions", sessions: [lead(), question] };
    return usual(request);
  };
  await act(async () => core.send([{ about: "sessions", project: "p" }]));
  await userEvent.click(await screen.findByRole("button", { name: /Why\?/ }));
  await click("questions.hand");
  expect(screen.queryByRole("dialog")).toBeNull();
  expect(screen.getByText("Because.").tagName).toBe("BLOCKQUOTE");
  expect(core.requests.some((r) => r.method === "send")).toBe(false);
  await userEvent.type(screen.getByRole("textbox"), "Use this{Enter}");
  const sent = `Use this\n\n${text("quote.answer")}\n\n> Because.`;
  expect(core.requests).toContainEqual({ method: "send", session: "s", text: sent });
});

test("a helper appears below its agent and can be stopped there", async () => {
  await openProject();
  const usual = core.answer;
  const helper = { ...lead(), id: "h", title: "Read the notes", kind: "helper", parent: "s" } as const;
  let working: SessionState = "working";
  core.answer = (request) => {
    if (request.method === "list_sessions")
      return { type: "sessions", sessions: [lead(), { ...helper, state: working }] };
    if (request.method === "attach" && request.session === "h") {
      const view = { state: working, entries: [], leftovers: [], fill: { used: 250, size: 1000 } };
      return { type: "attached", cursor: { stream: "x", seq: 0 }, view, missed: [] };
    }
    return usual(request);
  };
  await act(async () => core.send([{ about: "sessions", project: "p" }]));
  await userEvent.click(
    await screen.findByRole("button", { name: text("sessions.stopNamed", { name: "Read the notes" }) }),
  );
  expect(core.requests).toContainEqual({ method: "stop", session: "h" });
  const body = { kind: "helper", session: "h", account: "work", task: "Read", progress: "running" } as const;
  await tell({ type: "entry", entry: { id: "e", body } });
  expect(screen.getByText(text("context.unknown"))).toBeTruthy();
  await click("helper.open");
  expect(await screen.findByText(text("context.filled", { percent: "25" }))).toBeTruthy();
  working = "ready";
  await act(async () =>
    core.send([{ about: "session", session: "h", seq: 1, change: { type: "state", state: "ready" } }]),
  );
  await screen.findByText(text("helpers.done", { count: "1" }));
});

test("starting a helper shows its account and its whole task", async () => {
  await openProject();
  await tell({ type: "state", state: "awaiting_approval" });
  const operation = { type: "helper", account: "work", tool: "claude", task: "Read all notes" } as const;
  await tell({
    type: "entry",
    entry: { id: "q", body: { kind: "approval", operation, reason: null, decision: null } },
  });
  const request = screen.getByRole("region", { name: text("approval.helper") });
  for (const part of ["Claude Code · work", "Read all notes", text("helper.cost")])
    expect(request.textContent).toContain(part);
});

test("a proposed decision is changed and approved beside the words of the user", async () => {
  const ruling: Ruling = {
    id: "d",
    session: "s",
    title: "Indent",
    wording: "Four spaces.",
    document: "rules.md",
    response: "Use four spaces, please.",
    question: "Tabs or spaces?",
    reason: null,
    replaces: null,
    state: "proposed",
    intact: true,
  };
  await openProject();
  decisions = [ruling];
  await act(async () => core.send([{ about: "decisions", project: "p" }]));
  await userEvent.click(await screen.findByRole("button", { name: text("decisions.waiting", { count: "1" }) }));
  expect(screen.getByText(ruling.response)).toBeTruthy();
  const field = () => screen.getByLabelText(text("decisions.wording"));
  await userEvent.type(field(), " Always.");
  // The changed text outlives a look at another tab.
  await click("git.title");
  await userEvent.click(screen.getByRole("button", { name: text("decisions.waiting", { count: "1" }) }));
  expect(field()).toHaveProperty("value", "Four spaces. Always.");
  decisions = [{ ...ruling, state: "active", intact: false }];
  await click("decisions.approve");
  const verdict = { is: "approve", title: "Indent", wording: "Four spaces. Always.", document: "rules.md" };
  expect(core.requests).toContainEqual({ method: "settle_decision", project: "p", decision: "d", verdict });
  expect(await screen.findByText(text("decisions.changed"))).toBeTruthy();
});

test("only an account of an installed tool can be chosen and its limits are shown", async () => {
  await openProject();
  const usual = core.answer;
  const limits = { tested: "1.0", asks_for_files: false, closed_questions: false };
  core.answer = (request) => {
    if (request.method === "start_session") return { type: "session", session: { ...lead(), tool: "antigravity" } };
    if (request.method === "list_accounts") {
      const account = (tool: "claude" | "antigravity") => ({
        id: tool,
        tool,
        name: `my ${tool}`,
        home: `/home/${tool}`,
      });
      return { type: "accounts", accounts: [account("claude"), account("antigravity")], found: [] };
    }
    if (request.method === "read_usage") {
      if (request.account === "antigravity") throw { code: "usage_unsupported", detail: "", retry: true };
      return { type: "usage", usage: { plan: null, windows: [{ minutes: 300, used: 12, resets: null }] } };
    }
    if (request.method !== "list_tools") return usual(request);
    return {
      type: "tools",
      tools: [
        { tool: "claude", version: null, ...limits },
        { tool: "antigravity", version: "1.1", ...limits },
      ],
    };
  };
  await click("sessions.new");
  expect(await screen.findByRole("radio", { name: /my claude/ })).toHaveProperty("disabled", true);
  expect(screen.getByText(text("tools.files", { tool: "Antigravity" }))).toBeTruthy();
  expect(await screen.findByText(text("usage.used", { percent: "12" }))).toBeTruthy();
  expect(screen.getByText(text("usage.unknown"))).toBeTruthy();
  expect(screen.getByText(text("tools.untested", { version: "1.0" }))).toBeTruthy();
  await userEvent.click(screen.getByRole("button", { name: text("sessions.start", { tool: "my antigravity" }) }));
  expect(core.requests.find((r) => r.method === "start_session")).toMatchObject({
    tool: "antigravity",
    account: "antigravity",
  });
});

test("accounts are added, named and ordered by the user", async () => {
  await openProject();
  const usual = core.answer;
  let accounts: Account[] = [];
  const found = [{ tool: "codex", home: "/home/me/.codex-2" }] as const;
  core.answer = (request) => {
    if (request.method === "list_tools") return { type: "tools", tools: [] };
    if (request.method === "list_accounts") return { type: "accounts", accounts, found: [...found] };
    if (request.method === "read_usage") return { type: "usage", usage: { plan: null, windows: [] } };
    return usual(request);
  };
  await click("sessions.new");
  await screen.findByText(text("accounts.none"));
  accounts = ["one", "two"].map((id) => ({ id, tool: "codex", name: id, home: `/${id}` }));
  await userEvent.click(screen.getByRole("button", { name: text("accounts.addNamed", { name: found[0].home }) }));
  expect(core.requests).toContainEqual({ method: "add_account", ...found[0], name: "codex-2" });
  await userEvent.click(await screen.findByRole("button", { name: text("accounts.edit") }));
  await userEvent.click(screen.getByRole("button", { name: text("accounts.downNamed", { name: "one" }) }));
  expect(core.requests).toContainEqual({ method: "arrange_accounts", accounts: ["two", "one"] });
  const [name] = screen.getAllByLabelText(text("accounts.name"));
  await userEvent.clear(name as HTMLElement);
  await userEvent.type(name as HTMLElement, "work{Tab}");
  expect(core.requests).toContainEqual({ method: "rename_account", account: "one", name: "work" });
});

test("a used up account leads to a choice that is stored for later", async () => {
  await openProject();
  const usual = core.answer;
  const accounts = (["codex", "claude", "antigravity"] as const).map((tool) => ({
    id: tool,
    tool,
    name: `my ${tool}`,
    home: `/${tool}`,
  }));
  core.answer = (request) => {
    if (request.method === "list_accounts") return { type: "accounts", accounts, found: [] };
    if (request.method === "read_usage") return { type: "usage", usage: { plan: null, windows: [] } };
    if (request.method === "set_quota_policy") policy = request.policy;
    return usual(request);
  };
  state = "awaiting_quota";
  await tell({ type: "state", state });
  const save = await screen.findByRole("button", { name: text("quota.save") });
  expect(save).toHaveProperty("disabled", true);
  expect(screen.queryByText(text("quota.risk"))).toBeNull();
  await userEvent.click(screen.getByLabelText(text("quota.hand_off")));
  expect(screen.getByText(text("quota.risk"))).toBeTruthy();
  await userEvent.click(screen.getByLabelText(text("quota.listed")));
  await userEvent.click(save);
  expect(core.requests).toContainEqual({
    method: "set_quota_policy",
    session: "s",
    policy: { when: "hand_off", order: "listed", other_tools: false },
  });
  const now = text("quota.now", { choice: text("quota.hand_off") });
  await userEvent.click(await screen.findByRole("button", { name: now }));
  expect(screen.queryByRole("button", { name: text("handoff.startNamed", { name: "my antigravity" }) })).toBeNull();
  await userEvent.click(await screen.findByRole("button", { name: text("handoff.startNamed", { name: "my claude" }) }));
  expect(core.requests).toContainEqual({ method: "hand_off", session: "s", account: "claude" });
});

test("files open as tabs that close one by one", async () => {
  documents = ["a.png", "b.png"].map((path) => ({ path, draft: false }));
  await openProject();
  const usual = core.answer;
  core.answer = (request) => (request.method === "read_bytes" ? { type: "bytes", data: "" } : usual(request));
  await userEvent.click(await screen.findByTitle("a.png"));
  await userEvent.click(screen.getByTitle("b.png"));
  await click("git.title");
  const names = () => screen.queryAllByRole("tab").map((tab) => tab.textContent);
  expect(names()).toEqual(["a.png", "b.png", "Git"]);
  expect(await screen.findByText(text("git.none"))).toBeTruthy();
  await userEvent.keyboard("{Control>}w{/Control}");
  expect(names()).toEqual(["a.png", "b.png"]);
  expect(screen.getByRole("tab", { selected: true }).textContent).toBe("b.png");
  await userEvent.click(screen.getByRole("button", { name: text("tabs.closeNamed", { name: "b.png" }) }));
  expect(await screen.findByRole("img", { name: "a.png" })).toBeTruthy();
});

test("closing asks only while an agent works", async () => {
  await openProject();
  expect(await core.mayClose()).toBe(true);
  state = "working";
  for (const [choice, closes] of [
    ["closing.stay", false],
    ["closing.continue", true],
    ["closing.stop", true],
  ] as const) {
    let result: boolean | undefined;
    await act(async () => void core.mayClose().then((may) => (result = may)));
    await screen.findByText(text("closing.title"));
    await userEvent.click(screen.getByRole("button", { name: text(choice), hidden: true }));
    expect(result).toBe(closes);
    expect(core.requests.some((r) => r.method === "stop_all")).toBe(choice === "closing.stop");
  }
});

test("closing names a long job that runs without an agent", async () => {
  await openProject();
  const usual = core.answer;
  core.answer = (request) =>
    request.method === "list_active" ? { type: "sessions", sessions: [lead()] } : usual(request);
  await act(async () => void core.mayClose());
  await screen.findByText(text("closing.jobs"));
  expect(screen.queryByText(text("closing.title"))).toBeNull();
});

test("an older core finishes before the project opens", async () => {
  let finish = () => {};
  core.refuse = ["contract_mismatch"];
  core.renewal = new Promise((resolve) => {
    finish = resolve;
  });
  trusted = true;
  render(<App />);
  await screen.findByText(text("renewing.title"));
  await click("renewing.stop");
  expect(core.renewed).toEqual([false, true]);
  await act(async () => finish());
  await screen.findByRole("textbox");
});

test("a switch shows its change and every account it reaches before it is saved", async () => {
  await openProject();
  const usual = core.answer;
  const skill = {
    kind: "skill",
    name: "plan",
    path: "/h/.claude/skills/plan/SKILL.md",
    source: "/h/ai/plan/SKILL.md",
    linked: true,
    scope: "account",
    state: "on",
    detail: "",
    switch: true,
    editable: true,
    fault: null,
  } as const;
  const setupOf = (name: string): AccountSetup => ({
    account: { id: name, tool: "claude", name, home: `/h/${name}` },
    resources: [skill],
  });
  const file: SetupFile = {
    path: "/h/ai/settings.json",
    text: '{"skillOverrides":{"plan":"off"}}',
    disk: { text: "{}", version: "1" },
    reach: ["one", "two"],
    edits: [{ at: "2026-12-24T10:00:00.000Z", old: "{ }" }],
  };
  core.answer = (request) => {
    if (request.method === "list_setup") return { type: "setup", accounts: [setupOf("one"), setupOf("two")] };
    if (request.method === "switch_setup") return { type: "setup_file", file };
    if (request.method === "list_tools") return { type: "tools", tools: [] };
    if (request.method === "list_installs") return { type: "installs", installs: [], runs: [] };
    return usual(request);
  };
  await click("setup.title");
  expect(await screen.findByText(text("setup.shared", { accounts: "two" }))).toBeTruthy();
  await userEvent.click(screen.getByRole("button", { name: text("setup.turnOffNamed", { name: "plan" }) }));
  expect(await screen.findByText(text("setup.reach", { accounts: "one, two" }))).toBeTruthy();
  expect(core.requests.some((request) => request.method === "save_setup")).toBe(false);
  // The prepared change outlives a look at another tab.
  await click("git.title");
  await click("setup.title");
  await click("setup.save");
  expect(core.requests).toContainEqual({
    method: "save_setup",
    project: "p",
    path: file.path,
    text: file.text,
    base: "1",
  });
  expect(await screen.findByText(text("setup.proof"))).toBeTruthy();
});

test("a tool is updated only after its command was shown", async () => {
  await openProject();
  const usual = core.answer;
  const command = "'/h/claude' update";
  core.answer = (request) => {
    if (request.method === "list_setup") return { type: "setup", accounts: [] };
    if (request.method === "list_tools") {
      const info = { version: "2.1.9", tested: "2.1.9", asks_for_files: true, closed_questions: true };
      return { type: "tools", tools: [{ tool: "claude", ...info }] };
    }
    if (request.method === "list_installs") {
      return { type: "installs", installs: [{ tool: "claude", path: "/h/claude", command, places: [] }], runs: [] };
    }
    if (request.method === "latest_version") return { type: "version", version: "2.1.10" };
    return usual(request);
  };
  await click("setup.title");
  await screen.findByText("2.1.9");
  expect(core.requests.some((request) => request.method === "latest_version")).toBe(false);
  await click("installs.look");
  await userEvent.click(
    await screen.findByRole("button", { name: text("installs.updateNamed", { tool: "Claude Code" }) }),
  );
  expect(screen.getByText(command)).toBeTruthy();
  expect(core.requests.some((request) => request.method === "run_install")).toBe(false);
  await click("installs.run");
  expect(core.requests).toContainEqual({ method: "run_install", tool: "claude", command });
});
