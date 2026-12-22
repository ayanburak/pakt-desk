/**
 * file: ui/shared/markdown.tsx
 * importable: yes
 *
 * description: Draws Markdown as React elements with the parser the editor already uses.
 */

// NOTE: HTML inside the text is shown as text. Nothing an agent writes can therefore become an
// element, load an image or run a script.

import type { SyntaxNode } from "@lezer/common";
import { GFM, parser } from "@lezer/markdown";
import { createContext, type ReactNode, useContext, useMemo } from "react";

const reader = parser.configure(GFM);
const MARKS = new Set([
  "HeaderMark",
  "EmphasisMark",
  "StrikethroughMark",
  "CodeMark",
  "LinkMark",
  "LinkTitle",
  "QuoteMark",
  "ListMark",
  "CodeInfo",
  "TableDelimiter",
  "LinkReference",
]);

/** Receives the target of a link the reader chose. */
export const FollowLink = createContext<(target: string) => void>(() => {});

/** Shows Markdown text. */
export function Markdown({ text }: { text: string }) {
  const parts = useMemo(() => inside(reader.parse(text).topNode, text), [text]);
  return <div className="markdown">{parts}</div>;
}

// Draws the children of a node and the plain text between them.
function inside(node: SyntaxNode, text: string): ReactNode[] {
  const out: ReactNode[] = [];
  const leaf = !["Document", "BulletList", "OrderedList", "Table", "TableHeader", "TableRow", "Blockquote"].includes(
    node.name,
  );
  let at = node.from;
  for (let child = node.firstChild; child; child = child.nextSibling) {
    if (leaf && child.from > at) out.push(text.slice(at, child.from));
    out.push(draw(child, text));
    at = child.to;
  }
  if (leaf && at < node.to) out.push(text.slice(at, node.to));
  return out;
}

function draw(node: SyntaxNode, text: string): ReactNode {
  const { name, from } = node;
  if (MARKS.has(name)) return null;
  const level = /^(?:ATX|Setext)Heading(\d)$/.exec(name)?.[1];
  if (level) {
    // The page already has its own headings, those of an answer start one level deeper.
    const Heading = `h${Math.min(6, Number(level) + 1)}` as "h2";
    return <Heading key={from}>{inside(node, text)}</Heading>;
  }
  switch (name) {
    case "Paragraph":
      return <p key={from}>{inside(node, text)}</p>;
    case "StrongEmphasis":
      return <strong key={from}>{inside(node, text)}</strong>;
    case "Emphasis":
      return <em key={from}>{inside(node, text)}</em>;
    case "Strikethrough":
      return <s key={from}>{inside(node, text)}</s>;
    case "InlineCode":
      return <code key={from}>{inside(node, text)}</code>;
    case "FencedCode":
    case "CodeBlock":
      return (
        <pre key={from}>
          {node
            .getChildren("CodeText")
            .map((part) => text.slice(part.from, part.to))
            .join("")}
        </pre>
      );
    case "Blockquote":
      return <blockquote key={from}>{inside(node, text)}</blockquote>;
    case "BulletList":
      return <ul key={from}>{inside(node, text)}</ul>;
    case "OrderedList":
      return (
        <ol key={from} start={Number.parseInt(text.slice(from, from + 9), 10) || 1}>
          {inside(node, text)}
        </ol>
      );
    case "ListItem":
      return <li key={from}>{inside(node, text)}</li>;
    case "TaskMarker":
      return <input key={from} type="checkbox" checked={/x/i.test(text.slice(from, node.to))} disabled />;
    case "HorizontalRule":
      return <hr key={from} />;
    case "HardBreak":
      return <br key={from} />;
    case "Escape":
      return text.slice(from + 1, node.to);
    case "Table":
      return (
        <div key={from} className="wide">
          <table>
            <tbody>{inside(node, text)}</tbody>
          </table>
        </div>
      );
    case "TableHeader":
    case "TableRow": {
      const Cell = name === "TableHeader" ? "th" : "td";
      return (
        <tr key={from}>
          {node.getChildren("TableCell").map((cell) => (
            <Cell key={cell.from}>{inside(cell, text)}</Cell>
          ))}
        </tr>
      );
    }
    case "Link":
    case "Autolink":
    case "URL": {
      const url = name === "URL" ? node : node.getChild("URL");
      if (!url) return text.slice(from, node.to);
      const target = text.slice(url.from, url.to).replace(/^<|>$/g, "");
      return <Link key={from} target={target} label={name === "Link" ? withoutUrl(node, text) : target} />;
    }
    case "Image":
      return text.slice(from, node.to);
    case "Task":
      return inside(node, text);
    default:
      return text.slice(from, node.to);
  }
}

function withoutUrl(node: SyntaxNode, text: string): ReactNode[] {
  const out: ReactNode[] = [];
  let at = node.from;
  for (let child = node.firstChild; child && text[child.from] !== "]"; child = child.nextSibling) {
    if (child.from > at) out.push(text.slice(at, child.from));
    out.push(draw(child, text));
    at = child.to;
  }
  const end = node.getChildren("LinkMark").find((mark) => text[mark.from] === "]");
  if (end && end.from > at) out.push(text.slice(at, end.from));
  return out;
}

// A real link would replace the whole window, so the page never navigates by itself.
function Link({ target, label }: { target: string; label: ReactNode }) {
  const follow = useContext(FollowLink);
  return (
    <button type="button" className="link" title={target} onClick={() => follow(target)}>
      {label}
    </button>
  );
}
