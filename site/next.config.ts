import { existsSync, readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import type { NextConfig } from "next";

// The version the page shows and puts in the package names comes from the
// settings app, which is what the release packages are built from.
const tauri = JSON.parse(readFileSync(new URL("../app/src-tauri/tauri.conf.json", import.meta.url), "utf8")) as { version: string };

// The newest GitHub release, saved by scripts/release.mjs before each build,
// or null before the first release.
const releaseFile = new URL("./scripts/.release.json", import.meta.url);
const release = existsSync(releaseFile) ? readFileSync(releaseFile, "utf8").trim() : "null";

const config: NextConfig = {
  // A static site: `next build` writes plain HTML, CSS and scripts into
  // dist/, which any static host can serve. No Node server is needed.
  output: "export",
  distDir: "dist",
  images: { unoptimized: true },
  env: { HM_VERSION: tauri.version, HM_RELEASE: release },
  poweredByHeader: false,
  // The page draws the mouse with the settings app's own drawing code
  // (app/src/components/mouse/draw.ts), so the build may read the whole repo.
  turbopack: { root: fileURLToPath(new URL("..", import.meta.url)) },
  experimental: {
    // The page's CSS goes into the HTML as a <style> tag, so the first paint
    // doesn't wait on a separate CSS file.
    inlineCss: true,
  },
};

export default config;
