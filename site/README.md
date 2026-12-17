# HeyMouse landing page

The one-page website for HeyMouse. It is a static site: plain HTML, CSS and
a small script, with nothing loaded from other hosts. Fonts are bundled.

Built with Vite, React and Tailwind CSS 4. The page is rendered to HTML at
build time, so it reads fine before the script runs, and React takes over in
the browser for the demos.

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

This type checks the site, builds the page into `dist/`, renders it to HTML,
and builds the settings app into `dist/app-preview/`. Every path is relative,
so `dist/` works from any folder or address.

## Preview

```sh
npm run preview     # serves dist/ at http://localhost:4173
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

## Where it goes

Where the site is published is not decided yet. `dist/` is all there is to
upload.

## Embedding the app

In demo mode only (not inside the Tauri app), the settings app reads three
things from its address, and the page also sends them as messages when they
change:

- `?screen=overview|buttons|ring|apps|sync` opens that screen
- `?theme=light|dark` follows the page's colours
- `?calm=1` cuts the app's motion, like the page's Calm setting

The code for this is `app/src/lib/preview.ts`.
