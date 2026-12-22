/**
 * file: ui/shared/core.ts
 * importable: yes
 *
 * description: The only place where the interface talks to the desktop window and the core.
 */

import { Channel, invoke } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { open } from "@tauri-apps/plugin-dialog";
import { openUrl } from "@tauri-apps/plugin-opener";
import type { ErrorInfo, Event, Request, Response } from "./contract";

type Signal = { type: "events"; events: Event[] } | { type: "disconnected" };
type Answer<T extends Response["type"]> = Extract<Response, { type: T }>;

/**
 * Connects to the core and starts it when needed.
 *
 * @param onEvents - Receives events in order.
 * @param onLost - Runs once when the connection ends.
 */
export function connect(onEvents: (events: Event[]) => void, onLost: () => void): Promise<void> {
  const signals = new Channel<Signal>();
  signals.onmessage = (signal) => (signal.type === "events" ? onEvents(signal.events) : onLost());
  return invoke("connect", { signals });
}

/** Waits until a core of an older version is gone. With stop its work ends at once. */
export const renew = (stop: boolean) => invoke<void>("renew", { stop });

/**
 * Asks before the window closes.
 *
 * @param mayClose - Returns false to keep the window open.
 * @returns A function that ends the watch.
 */
export function beforeClose(mayClose: () => Promise<boolean>): () => void {
  const watch = getCurrentWindow().onCloseRequested(async (event) => {
    if (!(await mayClose())) event.preventDefault();
  });
  return () => void watch.then((stop) => stop());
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

/** Calls a function for every group of events until the returned function runs. */
export type Listen = (listener: (events: Event[]) => void) => () => void;

/** Returns the folder the application was started with. */
export const startFolder = () => invoke<string | null>("start_folder");

/** Lets the user choose a folder, returns null when they close the dialog. */
export const chooseFolder = () => open({ directory: true });

/** Opens an address in the browser of the user. */
export const openAddress = (address: string) => openUrl(address);

/** Gives every thrown value the form of a core error. */
export function toError(value: unknown): ErrorInfo {
  return typeof value === "object" && value !== null && "code" in value
    ? (value as ErrorInfo)
    : { code: "other", detail: String(value), retry: false };
}
