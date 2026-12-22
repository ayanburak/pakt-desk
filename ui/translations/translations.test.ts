import { expect, test } from "vitest";
import en from "./en.json";
import tr from "./tr.json";

test("both languages have the same keys and places", () => {
  const places = (all: Record<string, string>) =>
    Object.fromEntries(Object.entries(all).map(([key, value]) => [key, value.match(/\{\w+\}/g) ?? []]));
  expect(places(tr)).toEqual(places(en));
  expect(Object.values({ ...en, ...tr }).every((value) => value.trim())).toBe(true);
});
