/**
 * file: vite.config.ts
 *
 * description: Builds the interface for the desktop window and runs its tests.
 */

import react from "@vitejs/plugin-react";
import { defineConfig } from "vitest/config";

export default defineConfig({
  plugins: [react()],
  clearScreen: false,
  server: { port: 5173, strictPort: true, watch: { ignored: ["**/target/**", "**/experiments/**"] } },
  build: { target: "safari18", assetsInlineLimit: 0 },
  test: { environment: "jsdom", include: ["ui/**/*.test.{ts,tsx}"], restoreMocks: true },
});
