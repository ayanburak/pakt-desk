/**
 * file: ui/app/links.ts
 * importable: yes
 *
 * description: Decides where a link in a document or an answer leads.
 */

export type Goal = { to: "browser"; address: string } | { to: "document"; path: string } | { to: "nowhere" };

/**
 * Resolves a link.
 *
 * @param target - The link the way it was written.
 * @param root - The absolute folder of the project.
 * @param from - The document that holds the link, or null for an answer.
 */
export function goalOf(target: string, root: string, from: string | null): Goal {
  if (/^(https?|mailto):/i.test(target)) return { to: "browser", address: target };
  let path = target
    .replace(/^file:\/\//i, "")
    .replace(/#.*$/, "")
    .replace(/:\d+(:\d+)?$/, "");
  try {
    path = decodeURIComponent(path);
  } catch {
    // A stray percent sign belongs to the name.
  }
  if (path.startsWith(`${root}/`)) path = path.slice(root.length + 1);
  else if (path.startsWith("/") || /^\w+:/.test(path)) return { to: "nowhere" };
  else if (from?.includes("/")) path = `${from.slice(0, from.lastIndexOf("/"))}/${path}`;
  const parts: string[] = [];
  for (const part of path.split("/")) {
    if (part === ".." && parts.pop() === undefined) return { to: "nowhere" };
    if (part && part !== "." && part !== "..") parts.push(part);
  }
  return parts.length ? { to: "document", path: parts.join("/") } : { to: "nowhere" };
}
