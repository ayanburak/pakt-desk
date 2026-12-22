/**
 * file: ui/features/document/endings.ts
 * importable: yes
 *
 * description: Translates between the bytes of a file and the lines of the editor.
 */

// NOTE: The editor separates lines with a single character. A file that uses only the Windows
// ending is converted both ways. A file that mixes endings keeps the extra characters inside its
// lines, invisible but preserved, otherwise a small edit would change every other line.

export type Ending = "\n" | "\r\n";

/** Finds the ending a file uses throughout. A mixed file counts as the plain one. */
export function endingOf(raw: string): Ending {
  return raw.includes("\r\n") && !/\r(?!\n)|(?<!\r)\n/.test(raw) ? "\r\n" : "\n";
}

export const toEditor = (raw: string, ending: Ending) => (ending === "\n" ? raw : raw.replaceAll("\r\n", "\n"));
export const toFile = (text: string, ending: Ending) => (ending === "\n" ? text : text.replaceAll("\n", "\r\n"));
