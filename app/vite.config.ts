import path from "node:path";
import react from "@vitejs/plugin-react";
import tailwindcss from "@tailwindcss/vite";
import { defineConfig } from "vite";

// Tauri serves the built files itself, so the dev server only needs a fixed
// port and must not clear the terminal Tauri prints to.
export default defineConfig({
  plugins: [react(), tailwindcss()],
  resolve: {
    alias: [
      { find: "@", replacement: path.resolve(import.meta.dirname, "src") },
      // shadcn components import `cn` from the cn package; send them to our
      // themed instance so they merge the design's own class names correctly.
      { find: /^cn$/, replacement: path.resolve(import.meta.dirname, "src/lib/utils.ts") },
    ],
  },
  clearScreen: false,
  server: { port: 1420, strictPort: true },
  build: { target: "safari15", outDir: "dist" },
});
