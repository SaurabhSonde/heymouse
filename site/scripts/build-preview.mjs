// Builds the settings app (../app) in its demo mode into dist/app-preview/,
// for the "01 The app" section's iframe. Outside Tauri the app runs on demo
// data, so this is the shipped app with a pretend mouse. Needs the app's
// packages installed (`npm ci` in app/).
import { spawnSync } from "node:child_process";
import { existsSync } from "node:fs";
import { fileURLToPath } from "node:url";

const site = fileURLToPath(new URL("..", import.meta.url));
const app = fileURLToPath(new URL("../../app/", import.meta.url));
const out = site + "dist/app-preview";

if (!existsSync(app + "node_modules")) {
  console.error("app/node_modules is missing: run `npm ci` in app/ first.");
  process.exit(1);
}
const run = (args) => {
  const r = spawnSync("npm", args, { cwd: app, stdio: "inherit" });
  if (r.status !== 0) process.exit(r.status ?? 1);
};
// The app's own prebuild step makes a generated file its build needs.
run(["run", "prebuild"]);
// A source map ships beside the script so browser tools can show the real
// code. Browsers only fetch it when developer tools are open.
run(["exec", "--", "vite", "build", "--base", "./", "--outDir", out, "--emptyOutDir", "--sourcemap"]);
console.log("built the app preview into dist/app-preview");
