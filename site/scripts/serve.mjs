// Serves the static export in dist/ the way a static host would, for
// `npm run preview`. `next start` doesn't serve an `output: "export"` build.
// Usage: node scripts/serve.mjs [port]   (default 4173)
import { createReadStream, existsSync, statSync } from "node:fs";
import { createServer } from "node:http";
import { extname, join, normalize } from "node:path";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("../dist/", import.meta.url));
const port = Number(process.argv[2] ?? process.env.PORT ?? 4173);

const types = {
  ".html": "text/html; charset=utf-8",
  ".js": "text/javascript; charset=utf-8",
  ".css": "text/css; charset=utf-8",
  ".json": "application/json",
  ".webmanifest": "application/manifest+json",
  ".txt": "text/plain; charset=utf-8",
  ".xml": "application/xml",
  ".svg": "image/svg+xml",
  ".png": "image/png",
  ".ico": "image/x-icon",
  ".woff2": "font/woff2",
};

const isFile = (p) => existsSync(p) && statSync(p).isFile();

// "/" -> index.html, "/a" -> a, a.html or a/index.html, like most static hosts.
function resolve(urlPath) {
  const clean = normalize(decodeURIComponent(urlPath)).replace(/^(\.\.[/\\])+/, "");
  const base = join(root, clean);
  if (!base.startsWith(root)) return null;
  for (const p of [base, base + ".html", join(base, "index.html")]) if (isFile(p)) return p;
  return null;
}

if (!existsSync(root)) {
  console.error("dist/ is missing: run `npm run build` first.");
  process.exit(1);
}

createServer((req, res) => {
  const file = resolve(new URL(req.url ?? "/", "http://x").pathname);
  const status = file ? 200 : 404;
  const path = file ?? join(root, "404.html");
  res.writeHead(status, { "content-type": types[extname(path)] ?? "application/octet-stream" });
  createReadStream(path).pipe(res);
}).listen(port, () => console.log(`serving dist/ on http://localhost:${port}`));
