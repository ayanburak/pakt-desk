/**
 * file: ui/features/session/quote.tsx
 * importable: yes
 *
 * description: A passage of a document that travels with a message.
 */

import { text } from "../../shared/text";

export type Quote = { path: string; text: string };

/** Adds the passage as a Markdown quotation, so the user sees what was sent. The message stays first and names the session. */
export function withQuote(quote: Quote | null, message: string): string {
  if (!quote) return message;
  const lines = quote.text.split("\n").map((line) => (line ? `> ${line}` : ">"));
  return `${message}\n\n\`${quote.path}\`\n\n${lines.join("\n")}`;
}

/** Shows the passage before it is sent. */
export function Passage({ quote, onRemove }: { quote: Quote; onRemove?: () => void }) {
  return (
    <div className="passage">
      <small>{quote.path}</small>
      <blockquote>{quote.text}</blockquote>
      {onRemove && (
        <button type="button" className="quiet" onClick={onRemove}>
          {text("quote.remove")}
        </button>
      )}
    </div>
  );
}
