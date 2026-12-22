import { beforeEach, expect, test, vi } from "vitest";
import type { DiskText, Draft, Request } from "../../shared/contract";
import { endingOf, toEditor, toFile } from "./endings";

// A disk and a draft store in a few lines. The real ones are covered by the Rust tests.
const core = vi.hoisted(() => ({ disk: null as DiskText | null, draft: null as Draft | null, fail: "" }));
vi.mock("../../shared/core", () => ({
  toError: (value: unknown) => value,
  ask: async (_: string, request: Request) => {
    if (core.fail) throw { code: core.fail, detail: "", retry: true };
    if (request.method === "open_document") return { disk: core.disk, draft: core.draft };
    if (request.method === "save_draft") core.draft = { text: request.text, base: request.base };
    if (request.method === "drop_draft") core.draft = null;
    if (request.method === "save_document") {
      if (request.base !== (core.disk?.version ?? null)) throw { code: "document_changed", detail: "", retry: true };
      core.disk = file(request.text);
      core.draft = null;
      return { version: core.disk.version };
    }
    return {};
  },
}));
const { OpenDocument } = await import("./document");

const file = (text: string): DiskText => ({ text, version: `v:${text}` });
async function open(text: string | null, draft: Draft | null = null) {
  core.disk = text === null ? null : file(text);
  core.draft = draft;
  const document = new OpenDocument("p", "a.md");
  document.onText = vi.fn();
  await document.load();
  return document;
}

beforeEach(() => {
  core.fail = "";
});

test("an edit becomes a draft and a save removes it", async () => {
  const document = await open("one");
  document.edit("one two");
  await document.keep();
  expect(core.draft).toEqual({ text: "one two", base: "v:one" });
  await document.save();
  expect([core.disk?.text, core.draft, document.state.dirty]).toEqual(["one two", null, false]);
});

test("undoing every edit removes the draft", async () => {
  const document = await open("one");
  document.edit("two");
  await document.keep();
  document.edit("one");
  await document.keep();
  expect([core.draft, document.state.dirty]).toEqual([null, false]);
});

test("a clean document follows the disk", async () => {
  const document = await open("one");
  core.disk = file("by the agent");
  await document.refresh();
  expect(document.onText).toHaveBeenCalledWith("by the agent");
  expect([document.text, document.state.dirty, document.state.conflict]).toEqual(["by the agent", false, null]);
});

test("a change under unsaved text becomes a conflict and nothing is overwritten", async () => {
  const document = await open("one");
  document.edit("mine");
  core.disk = file("agent");
  await document.save();
  expect([core.disk.text, document.text, document.state.conflict?.text]).toEqual(["agent", "mine", "agent"]);
  await document.save();
  expect(core.disk.text).toBe("agent");
  await document.settle("mine and agent");
  expect([core.disk?.text, document.state.dirty, document.state.conflict]).toEqual(["mine and agent", false, null]);
});

test("taking the text from the disk forgets the draft", async () => {
  const document = await open("agent", { text: "mine", base: "v:one" });
  expect([document.text, document.state.conflict?.text]).toEqual(["mine", "agent"]);
  await document.settle(document.other());
  expect([core.disk?.text, core.draft, document.state.dirty]).toEqual(["agent", null, false]);
});

test("a draft returns as unsaved text", async () => {
  const document = await open("one", { text: "one two", base: "v:one" });
  expect([document.text, document.state.dirty, document.state.conflict]).toEqual(["one two", true, null]);
  document.edit("one");
  expect(document.state.dirty).toBe(false);
});

test("a deleted file can be saved again when it holds unsaved text", async () => {
  const document = await open("one");
  document.edit("mine");
  core.disk = null;
  await document.refresh();
  expect(document.state.deleted).toBe(true);
  await document.save();
  expect((core.disk as DiskText | null)?.text).toBe("mine");
});

test("text typed during a save stays unsaved", async () => {
  const document = await open("one");
  document.edit("two");
  const saving = document.save();
  await Promise.resolve();
  document.edit("three");
  await saving;
  expect([document.state.dirty, document.text]).toEqual([core.disk?.text !== "three", "three"]);
});

test("a failed save keeps the text and explains itself", async () => {
  const document = await open("one");
  document.edit("two");
  core.fail = "document_failed";
  await document.save();
  expect([document.text, document.state.dirty, document.state.error?.code]).toEqual(["two", true, "document_failed"]);
});

test.each(["a\r\nb\r\n", "a\nb", "a\r\nb\nc\r", "", "\ufeffa\r\n"])("line endings of %j survive", (raw) => {
  const ending = endingOf(raw);
  expect(toFile(toEditor(raw, ending), ending)).toBe(raw);
});
