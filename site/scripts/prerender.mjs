// Writes the page's markup into dist/index.html, so it shows (and reads)
// before any script runs. Runs after `vite build` and `vite build --ssr`.
import { readFileSync, rmSync, writeFileSync } from "node:fs";
import { fileURLToPath, pathToFileURL } from "node:url";

const root = fileURLToPath(new URL("..", import.meta.url));
const html = readFileSync(root + "dist/index.html", "utf8");
const { render } = await import(pathToFileURL(root + "dist-ssr/entry-server.js").href);
if (!html.includes("<!--app-->")) throw new Error("dist/index.html has no <!--app--> mark");
writeFileSync(root + "dist/index.html", html.replace("<!--app-->", render()));
rmSync(root + "dist-ssr", { recursive: true, force: true });
console.log("prerendered dist/index.html");
