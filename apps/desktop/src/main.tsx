import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { App } from "./App.tsx";
import { LayoutProvider } from "./layout.tsx";
import "./style.css";

const root = document.getElementById("root");
if (!root) throw new Error("Element #root fehlt");
createRoot(root).render(
  <StrictMode>
    <LayoutProvider>
      <App />
    </LayoutProvider>
  </StrictMode>,
);
