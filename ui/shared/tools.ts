/**
 * file: ui/shared/tools.ts
 * importable: yes
 *
 * description: The names of the AI tools.
 */

import type { Tool } from "./contract";

/** Names are no translated text, every language uses them. */
export const TOOL_NAMES: Record<Tool, string> = {
  codex: "Codex",
  claude: "Claude Code",
  antigravity: "Antigravity",
};
