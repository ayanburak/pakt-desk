/**
 * file: ui/shared/text.ts
 * importable: yes
 *
 * description: Interface text in the language of the system.
 */

// NOTE: Both languages are small enough to ship together. The compiler rejects a key that the
// English file does not have, a test compares the two files.

import en from "../translations/en.json";
import tr from "../translations/tr.json";

export type TextKey = keyof typeof en;

export const language = navigator.language.toLowerCase().startsWith("tr") ? "tr" : "en";
const texts: Record<TextKey, string> = language === "tr" ? tr : en;

/** Returns the text of a key and fills in its named places. */
export function text(key: TextKey, values: Record<string, string> = {}): string {
  return Object.entries(values).reduce((all, [name, value]) => all.replace(`{${name}}`, value), texts[key] ?? en[key]);
}

/** Explains an error code, an unknown code gets a general explanation. */
export function explain(code: string): string {
  const key = `error.${code}`;
  return key in en ? text(key as TextKey) : text("error.other");
}
