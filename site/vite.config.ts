import { readFileSync } from "node:fs";
import react from "@vitejs/plugin-react";
import tailwindcss from "@tailwindcss/vite";
import { defineConfig } from "vite";

// The version the page shows and puts in the package names comes from the
// settings app, which is what the release packages are built from.
const tauri = JSON.parse(readFileSync(new URL("../app/src-tauri/tauri.conf.json", import.meta.url), "utf8")) as { version: string };

export default defineConfig({
  // Relative, so the built page works from any folder or host.
  base: "./",
  plugins: [react(), tailwindcss()],
  define: { __HM_VERSION__: JSON.stringify(tauri.version) },
  build: { target: "safari15", outDir: "dist" },
});
