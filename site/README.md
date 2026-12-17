# HeyMouse landing page

The one-page website for HeyMouse. It is a static site: plain HTML, CSS and
a small script, with nothing loaded from other hosts. Fonts are bundled.

Built with Next.js 16 (App Router, TypeScript), React and Tailwind CSS 4, as
a static export: `next build` renders the page to HTML at build time, so it
reads fine before the script runs, and React takes over in the browser for the
demos. There is no server code.

The "01 The app" section shows the real settings app from `../app`, built in
its demo mode with a pretend MX Master 4, in an iframe.

## Build

Install the packages of both the site and the app once:

```sh
(cd ../app && npm ci)
npm ci
```

Then build:

```sh
npm run build
```

This type checks the site, exports the page into `dist/`, and builds the
settings app into `dist/app-preview/`. The page's paths start at `/` (for
example `/_next/...`), so `dist/` has to be served from the root of a domain,
not from a subfolder.

## Preview

```sh
npm run preview     # serves dist/ at http://localhost:4173 (scripts/serve.mjs)
npm run dev         # live reload while editing; the app preview only works in npm run preview
```

## Screenshots

`scripts/shots.py` opens the built page in WebKitGTK, the engine behind
GNOME Web, at 1440, 1024, 768 and 390 pixels wide, light and dark, tries every
demo on the page, and saves PNGs. It fails if anything on the page is
requested from another host.

It needs Python 3 with PyGObject, WebKitGTK 4.1 and pycairo (on Ubuntu:
`python3-gi python3-gi-cairo gir1.2-webkit2-4.1`), and a display, or
`xvfb-run`:

```sh
npm run build
cd ..
xvfb-run -a -s "-screen 0 1920x1200x24" python3 site/scripts/shots.py site-shots
python3 site/scripts/shots.py site-shots --only "app preview"   # one group
```

## Search engines and share previews

The address is set once, in `src/site.ts` (`SITE_URL`, now
`https://heymouse.app`), with the title and descriptions. From it the build
makes the canonical link, Open Graph and Twitter tags, `robots.txt`,
`sitemap.xml`, `manifest.webmanifest` and the JSON-LD block. They live in
`src/app/` as `layout.tsx`, `page.tsx`, `robots.ts`, `sitemap.ts` and
`manifest.ts`.

Icons in `src/app/`: `icon.svg` (tab icon), `favicon.ico` (16, 32, 48),
`apple-icon.png` (180). `public/icon-192.png` and `icon-512.png` are for the
manifest. All come from the app's Wave icon.

The share image is `src/app/opengraph-image.png` (and the same picture as
`twitter-image.png`), 1200x630 and under 300 KB so WhatsApp shows the big
preview. Its alt text is in the `.alt.txt` files next to it. To change it,
edit `scripts/og/card.mjs`, then:

```sh
node scripts/og/card.mjs
xvfb-run -a python3 scripts/og/og.py   # Python with PyGObject and WebKitGTK 4.1, like shots.py
```

## Where it goes

Where the site is published is not decided yet. `dist/` is all there is to
upload, to the root of heymouse.app.

## Embedding the app

In demo mode only (not inside the Tauri app), the settings app reads three
things from its address, and the page also sends them as messages when they
change:

- `?screen=overview|buttons|ring|apps|sync` opens that screen
- `?theme=light|dark` follows the page's colours
- `?calm=1` cuts the app's motion, like the page's Calm setting

The code for this is `app/src/lib/preview.ts`.
