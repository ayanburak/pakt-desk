import { expect, test } from "vitest";
import { calm } from "./calm";

test("many calls during a run lead to one more run", async () => {
  let runs = 0;
  let finish = () => {};
  const call = calm(() => {
    runs++;
    return new Promise<void>((resolve) => {
      finish = resolve;
    });
  });
  call();
  call();
  call();
  expect(runs).toBe(1);
  finish();
  await new Promise((resolve) => setTimeout(resolve));
  expect(runs).toBe(2);
  finish();
  await new Promise((resolve) => setTimeout(resolve));
  expect(runs).toBe(2);
});
