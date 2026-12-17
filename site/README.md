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

## Version and downloads follow the releases

Before each build, `scripts/release.mjs` reads the newest published GitHub
release, pre-releases included, and saves it to `scripts/.release.json`
(not committed). The page takes from it:

- the version in the nav and the hero, with a **Beta** label for a version
  below 1.0.0 or with a suffix like `1.2.0-beta.1` (the app uses the same
  rule, see `packaging/README.md`);
- the `.deb` and `.rpm` names in the install commands, and their download links;
- the release page link.

Before the first release, the page says the first release is coming soon and
shows the version from `app/src-tauri/tauri.conf.json`. If GitHub can't be
reached, the build keeps the last saved file and never fails. Set
`GITHUB_TOKEN` to lift GitHub's limit of 60 requests an hour, or point
`HM_RELEASES_FILE` at a saved copy of the API's answer to try made-up releases.

A new release reaches the live site because publishing it runs the `site`
job in `.github/workflows/packages.yml`, which calls a Cloudflare deploy hook.
Pushes to `main` rebuild the site as usual.

## Hosting on Cloudflare (one-time setup)

heymouse.app is a Cloudflare Worker named `heymouse` that only serves the
built site. `wrangler.jsonc` at the repo root says what it serves: the files
in `site/dist`, with the site's own 404 page for unknown addresses.

1. In Cloudflare, open **Workers & Pages**, choose **Create application**,
   pick GitHub and import `SaurabhSonde/heymouse`. Name the Worker
   `heymouse`; it must match `name` in `wrangler.jsonc`.
2. Build settings (**Settings > Builds**):
   - Branch: `main`
   - Root directory: leave empty (the repo root, because the site also builds `app/`)
   - Build command: `cd app && npm ci && cd ../site && npm ci && npm run build`
   - Deploy command: `npx wrangler deploy`
3. Under **Settings > Domains & Routes**, add `heymouse.app` as a custom domain.
4. Under **Settings > Builds > Deploy Hooks**, create a hook for the `main`
   branch and copy its address. Anyone with the address can start a build,
   so keep it secret.
5. In GitHub, open the repo's **Settings > Secrets and variables > Actions**
   and add a repository secret named `CLOUDFLARE_DEPLOY_HOOK` with that address.

From then on, publishing a release (beta or stable) rebuilds the site with
the new version and downloads. Without the secret, the `site` job only notes
that it's missing. To try the Worker locally after a build, run
`npx wrangler dev` from the repo root.

## Embedding the app

In demo mode only (not inside the Tauri app), the settings app reads three
things from its address, and the page also sends them as messages when they
change:

- `?screen=overview|buttons|ring|apps|sync` opens that screen
- `?theme=light|dark` follows the page's colours
- `?calm=1` cuts the app's motion, like the page's Calm setting

The code for this is `app/src/lib/preview.ts`.
