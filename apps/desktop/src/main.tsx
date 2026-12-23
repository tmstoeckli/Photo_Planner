import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { App } from "./App.tsx";
import { installEnterCommit } from "./enterCommit.ts";
import { LayoutProvider } from "./layout.tsx";
import { PaneApp } from "./PaneApp.tsx";
import { paneFromHash } from "./paneWindows.ts";
import "./style.css";

installEnterCommit(); // Enter übernimmt die Eingabe in jedem Fenster
const root = document.getElementById("root");
if (!root) throw new Error("Element #root fehlt");
// Gelöstes Fenster (G3): `index.html#pane=…` zeigt nur diese Ansicht.
const pane = paneFromHash(window.location.hash);
createRoot(root).render(
  <StrictMode>
    <LayoutProvider>{pane ? <PaneApp kind={pane} /> : <App />}</LayoutProvider>
  </StrictMode>,
);
