// Writes the share card's page (card.html) next to this file: the page
// og.py photographs into src/app/opengraph-image.png and twitter-image.png.
// Run with Node 22.18 or newer (it reads ../../src/mouse.ts as TypeScript).
import { readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { mouseSvg } from "../../src/mouse.ts";

const here = fileURLToPath(new URL(".", import.meta.url));
const fonts = fileURLToPath(new URL("../../node_modules/@fontsource-variable/", import.meta.url));
const mark = readFileSync(here + "mark.svg", "utf8");

const html = `<!doctype html><html><head><meta charset="utf-8"><style>
@font-face { font-family: Geist; src: url("file://${fonts}geist/files/geist-latin-wght-normal.woff2") format("woff2"); font-weight: 100 900; }
@font-face { font-family: GeistMono; src: url("file://${fonts}geist-mono/files/geist-mono-latin-wght-normal.woff2") format("woff2"); font-weight: 100 900; }
* { box-sizing: border-box; margin: 0; }
html, body { width: 1200px; height: 630px; overflow: hidden; background: #FBFBFA; }
body { font-family: Geist; color: #0B0B0C; position: relative; -webkit-font-smoothing: antialiased; }
.grid { position: absolute; inset: 0; background-image: radial-gradient(rgba(11,11,12,.10) 1px, transparent 1.2px); background-size: 24px 24px;
  -webkit-mask-image: radial-gradient(ellipse 60% 75% at 78% 50%, #000 10%, transparent 75%); }
.glow { position: absolute; width: 520px; height: 520px; left: 640px; top: 70px; border-radius: 50%;
  background: radial-gradient(circle, rgba(255,90,31,.20), rgba(255,90,31,0) 65%); }
.copy { position: absolute; left: 80px; top: 76px; width: 600px; }
.brand { display: flex; align-items: center; gap: 12px; font-size: 30px; letter-spacing: -0.03em; }
.brand svg { width: 46px; height: 46px; }
.brand b { font-weight: 620; }
.brand span { font-weight: 400; }
h1 { margin-top: 64px; font-size: 76px; line-height: 0.98; font-weight: 620; letter-spacing: -0.052em; }
h1 i { font-style: normal; color: #FF5A1F; }
p { margin-top: 26px; font-size: 26px; line-height: 1.35; color: #5B5B62; letter-spacing: -0.012em; width: 520px; }
.pills { position: absolute; left: 80px; bottom: 64px; display: flex; gap: 10px; }
.pill { font-size: 19px; padding: 9px 16px; border-radius: 999px; border: 1.5px solid rgba(11,11,12,.12); background: #fff; color: #2A2A2E; font-weight: 500; letter-spacing: -0.01em; }
.pill.on { background: #0B0B0C; border-color: #0B0B0C; color: #FBFBFA; }
.mouse { position: absolute; left: 770px; top: 44px; width: 400px; height: 540px; transform: rotate(8deg) scale(0.9); transform-origin: 50% 50%; }
.tag { position: absolute; display: flex; align-items: center; gap: 10px; font-size: 18px; font-weight: 520; color: #0B0B0C; letter-spacing: -0.01em;
  background: rgba(255,255,255,.92); border: 1.5px solid rgba(11,11,12,.10); border-radius: 999px; padding: 8px 15px 8px 11px;
  box-shadow: 0 6px 18px rgba(11,11,12,.08); }
.tag::before { content: ""; width: 10px; height: 10px; border-radius: 50%; background: #FF5A1F; box-shadow: 0 0 0 4px rgba(255,90,31,.18); }
.url { position: absolute; right: 64px; bottom: 40px; font-family: GeistMono; font-size: 18px; color: #8A8A90; letter-spacing: -0.01em; }
</style></head><body>
<div class="grid"></div><div class="glow"></div>
<div class="copy">
  <div class="brand">${mark}<div><span>hey</span><b>mouse</b></div></div>
  <h1>The mouse app Linux never had<i>.</i></h1>
  <p>Set every button, feel haptic clicks and give every app its own setup.</p>
</div>
<div class="pills"><div class="pill on">Free for Linux</div><div class="pill">Logitech mice</div><div class="pill">Wayland and X11</div></div>
<svg class="mouse" viewBox="0 0 400 540" xmlns="http://www.w3.org/2000/svg">${mouseSvg("og")}</svg>
<div class="tag" style="left: 1000px; top: 300px">Every button</div>
<div class="tag" style="left: 630px; top: 486px">Haptic clicks</div>
<div class="url">heymouse.app</div>
</body></html>`;
writeFileSync(here + "card.html", html);
console.log("wrote " + here + "card.html");
