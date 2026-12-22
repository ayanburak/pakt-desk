/**
 * file: ui/shared/memory.ts
 * importable: yes
 *
 * description: Remembers small conveniences of the window, such as a panel width.
 */

// TODO: These values belong to the settings files once the settings subsystem exists. Losing them
// costs nothing but a panel width or the last opened document.

import { useCallback, useState } from "react";

/** Works like useState and keeps the value for the next start. */
export function useMemory<T>(key: string, first: T): [T, (value: T) => void] {
  const [value, setValue] = useState<T>(() => {
    try {
      const stored = localStorage.getItem(key);
      return stored === null ? first : JSON.parse(stored);
    } catch {
      return first;
    }
  });
  const keep = useCallback(
    (next: T) => {
      setValue(next);
      try {
        localStorage.setItem(key, JSON.stringify(next));
      } catch {
        // The window works without the memory.
      }
    },
    [key],
  );
  return [value, keep];
}
