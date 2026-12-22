/**
 * file: ui/shared/calm.ts
 * importable: yes
 *
 * description: Keeps work that is asked for too often from piling up.
 */

/** Runs work once at a time. Calls during a run lead to exactly one more run. */
export function calm(work: () => Promise<unknown>): () => void {
  let [running, again] = [false, false];
  const run = async () => {
    if (running) {
      again = true;
      return;
    }
    running = true;
    do {
      again = false;
      await work();
    } while (again);
    running = false;
  };
  return () => void run();
}
