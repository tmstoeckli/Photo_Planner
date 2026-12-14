import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";

// Tauri lädt im Entwicklungsmodus http://localhost:1420, im Build die Dateien aus dist/.
export default defineConfig({
  plugins: [react()],
  clearScreen: false,
  server: { port: 1420, strictPort: true },
  build: { target: "es2022", outDir: "dist", emptyOutDir: true },
});
