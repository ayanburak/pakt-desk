/**
 * file: ui/features/document/kind.ts
 * importable: yes
 *
 * description: Decides from its name how a file is shown.
 */

/** The types a picture can have, by the ending of its name. */
export const PICTURES: Record<string, string> = {
  avif: "image/avif",
  bmp: "image/bmp",
  gif: "image/gif",
  ico: "image/x-icon",
  jpeg: "image/jpeg",
  jpg: "image/jpeg",
  png: "image/png",
  svg: "image/svg+xml",
  webp: "image/webp",
};

export const endingOfName = (path: string) => /\.([^./]+)$/.exec(path)?.[1]?.toLowerCase() ?? "";

/** Everything that is neither a picture nor Markdown opens as text. */
export function kindOf(path: string): "markdown" | "image" | "text" {
  const ending = endingOfName(path);
  if (ending === "md" || ending === "markdown") return "markdown";
  return ending in PICTURES ? "image" : "text";
}
