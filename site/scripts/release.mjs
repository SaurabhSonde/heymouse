// Reads the newest published GitHub release of HeyMouse, pre-releases
// included, and saves what the page needs (version, beta or not, and the
// .deb and .rpm download links) to scripts/.release.json. next.config.ts
// reads that file, so every build shows the current release.
//
// It runs before `next build` and `next dev`. A new release reaches the live
// site when packages.yml calls the Cloudflare Pages deploy hook, which
// rebuilds the site (see site/README.md).
//
// It never fails the build: with no network it keeps the last file it saved,
// and with no release yet it saves `null`, so the page shows "coming soon".
// Set GITHUB_TOKEN to avoid GitHub's limit of 60 requests an hour. To try
// the page with made-up releases, point HM_RELEASES_FILE at a saved copy of
// the API's answer.
import { existsSync, readFileSync, writeFileSync } from "node:fs";

const REPO = "SaurabhSonde/heymouse";
const OUT = new URL("./.release.json", import.meta.url);

/** The download for one package type, or null when the release has none. */
function asset(release, ext) {
  const a = release.assets.find((x) => x.name.endsWith(ext) && x.state === "uploaded");
  return a ? { name: a.name, url: a.browser_download_url } : null;
}

async function load() {
  if (process.env.HM_RELEASES_FILE) return JSON.parse(readFileSync(process.env.HM_RELEASES_FILE, "utf8"));
  const headers = { Accept: "application/vnd.github+json", "User-Agent": "heymouse-site-build" };
  if (process.env.GITHUB_TOKEN) headers.Authorization = `Bearer ${process.env.GITHUB_TOKEN}`;
  const res = await fetch(`https://api.github.com/repos/${REPO}/releases?per_page=20`, {
    headers,
    signal: AbortSignal.timeout(15000),
  });
  if (!res.ok) throw new Error(`GitHub answered ${res.status}`);
  return res.json();
}

async function main() {
  const list = await load();
  // Drafts only show with a token; they aren't released yet.
  const published = list
    .filter((r) => !r.draft && r.published_at)
    .sort((a, b) => Date.parse(b.published_at) - Date.parse(a.published_at));
  const r = published[0];
  const release = r
    ? {
        tag: r.tag_name,
        version: r.tag_name.replace(/^v/, ""),
        prerelease: r.prerelease,
        url: r.html_url,
        published: r.published_at,
        deb: asset(r, ".deb"),
        rpm: asset(r, ".rpm"),
      }
    : null;
  writeFileSync(OUT, JSON.stringify(release, null, 2) + "\n");
  console.log(release ? `Release: ${release.tag}${release.prerelease ? " (pre-release)" : ""}` : "Release: none yet, the page shows coming soon");
}

main().catch((e) => {
  if (!existsSync(OUT)) writeFileSync(OUT, "null\n");
  console.warn(`Couldn't read the GitHub releases (${e.message}). Using the last saved release info.`);
});
