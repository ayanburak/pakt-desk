/**
 * file: ui/shared/core.ts
 * importable: yes
 *
 * description: The only place where the interface talks to the desktop window and the core.
 */

import { Channel, invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import type { ErrorInfo, Request, Response, SessionEvent } from "./contract";

type Signal = { type: "events"; events: SessionEvent[] } | { type: "disconnected" };
type Answer<T extends Response["type"]> = Extract<Response, { type: T }>;

/**
 * Connects to the core and starts it when needed.
 *
 * @param onEvents - Receives session events in order.
 * @param onLost - Runs once when the connection ends.
 */
export function connect(onEvents: (events: SessionEvent[]) => void, onLost: () => void): Promise<void> {
  const signals = new Channel<Signal>();
  signals.onmessage = (signal) => (signal.type === "events" ? onEvents(signal.events) : onLost());
  return invoke("connect", { signals });
}

/**
 * Sends a request and returns the answer of the expected type.
 *
 * @throws ErrorInfo when the core refuses the request.
 */
export async function ask<T extends Response["type"]>(expected: T, request: Request): Promise<Answer<T>> {
  const response = await invoke<Response>("request", { request });
  if (response.type !== expected) {
    throw {
      code: "other",
      detail: `expected ${expected}, received ${response.type}`,
      retry: false,
    } satisfies ErrorInfo;
  }
  return response as Answer<T>;
}

/** Returns the folder the application was started with. */
export const startFolder = () => invoke<string | null>("start_folder");

/** Lets the user choose a folder, returns null when they close the dialog. */
export const chooseFolder = () => open({ directory: true });

/** Gives every thrown value the form of a core error. */
export function toError(value: unknown): ErrorInfo {
  return typeof value === "object" && value !== null && "code" in value
    ? (value as ErrorInfo)
    : { code: "other", detail: String(value), retry: false };
}
