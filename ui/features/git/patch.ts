/**
 * file: ui/features/git/patch.ts
 * importable: yes
 *
 * description: Splits a comparison from Git into lines that can be drawn.
 */

export type Line = {
  kind: "added" | "removed" | "same" | "place";
  text: string;
  /** The line number in the old and in the new file. */
  old: number | null;
  now: number | null;
};

/** Reads the unified form. Everything before the first place is a header and left out. */
export function linesOf(patch: string): Line[] {
  const lines: Line[] = [];
  let [old, now, left, right] = [0, 0, 0, 0];
  for (const raw of patch.split("\n")) {
    // Inside a part the counts decide. A removed line may itself look like a header.
    if (left <= 0 && right <= 0) {
      const place = /^@@ -(\d+)(?:,(\d+))? \+(\d+)(?:,(\d+))? @@ ?(.*)$/.exec(raw);
      if (!place) continue;
      [old, now] = [Number(place[1]), Number(place[3])];
      [left, right] = [Number(place[2] ?? 1), Number(place[4] ?? 1)];
      lines.push({ kind: "place", text: place[5] ?? "", old: null, now: null });
      continue;
    }
    const text = raw.slice(1).replace(/\r$/, "");
    if (raw.startsWith("+")) {
      lines.push({ kind: "added", text, old: null, now: now++ });
      right--;
    } else if (raw.startsWith("-")) {
      lines.push({ kind: "removed", text, old: old++, now: null });
      left--;
    } else if (!raw.startsWith("\\")) {
      lines.push({ kind: "same", text, old: old++, now: now++ });
      left--;
      right--;
    }
  }
  return lines;
}

/** True when Git only says that two binary files differ. */
export const isBinary = (patch: string) => /^Binary files .* differ$/m.test(patch) && !patch.includes("\n@@ ");
