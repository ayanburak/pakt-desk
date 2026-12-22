/**
 * file: ui/features/document/places.ts
 * importable: yes
 *
 * description: Remembers the steps to undo and the place in the text while another tab is in front.
 */

type Place<Scroll> = { state: { doc?: string }; scroll: Scroll };
type File = { project: string; path: string };

// The editor module is large and loads late. This part stays apart so that closing a tab does not
// need it.
const places = new Map<string, Place<unknown>>();
const keyOf = ({ project, path }: File) => `${project}/${path}`;

export const keepPlace = (file: File, place: Place<unknown>) => void places.set(keyOf(file), place);

/** Returns the place only while it fits the text, the file may have changed meanwhile. */
export function placeOf<Scroll>(file: File & { text: string }): Place<Scroll> | null {
  const place = places.get(keyOf(file)) as Place<Scroll> | undefined;
  return place?.state.doc === file.text ? place : null;
}

export const forgetPlace = (file: File) => void places.delete(keyOf(file));
