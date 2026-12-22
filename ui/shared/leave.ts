/**
 * file: ui/shared/leave.ts
 * importable: yes
 *
 * description: Lets open work finish before the window closes.
 */

const LIMIT = 2000;
const tasks = new Set<() => Promise<unknown>>();

/** Adds work that has to run before the window closes. The returned function removes it. */
export function onLeave(task: () => Promise<unknown>): () => void {
  tasks.add(task);
  return () => tasks.delete(task);
}

/** Runs all work. A task that hangs cannot keep the window open. */
export const leave = () =>
  Promise.race([
    Promise.allSettled([...tasks].map((task) => task())),
    new Promise((resolve) => setTimeout(resolve, LIMIT)),
  ]);
