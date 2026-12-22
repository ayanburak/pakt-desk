/**
 * file: ui/app/main.tsx
 * importable: no
 *
 * description: Loads the fonts and styles and draws the window.
 */

import "@fontsource-variable/schibsted-grotesk/wght.css";
import "@fontsource/ibm-plex-mono/latin-400.css";
import "@fontsource/ibm-plex-mono/latin-ext-400.css";
import "./main.css";
import { createRoot } from "react-dom/client";
import { language } from "../shared/text";
import { App } from "./app";

document.documentElement.lang = language;
createRoot(document.getElementById("root") as HTMLElement).render(<App />);
