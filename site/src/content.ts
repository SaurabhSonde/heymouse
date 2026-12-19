// The page's copy that the script needs: lists, tabs and demo data.
// Everything here must stay true to what HeyMouse does today (see the
// repository's README and CONTRIBUTING.md); label anything not built yet.

import { toBox } from "./mouse";

export type Scr = "overview" | "buttons" | "ring" | "scroll" | "haptics" | "apps" | "sync" | "settings";

export const REPO = "https://github.com/SaurabhSonde/heymouse";
export const CONTRIBUTING = REPO + "/blob/main/CONTRIBUTING.md";
export const ISSUES = REPO + "/issues";
export const RELEASE_LIST = REPO + "/releases";

/** The app's version, from app/src-tauri/tauri.conf.json (see next.config.ts). */
type Asset = { name: string; url: string } | null;
/** The newest published GitHub release, pre-releases included (see scripts/release.mjs). */
export type Release = { tag: string; version: string; prerelease: boolean; url: string; published: string; deb: Asset; rpm: Asset };
export const RELEASE: Release | null = JSON.parse(process.env.HM_RELEASE || "null");

/** The released version, or before the first release the app's own version. */
export const VERSION: string = RELEASE?.version ?? process.env.HM_VERSION ?? "";
/**
 * A version below 1.0.0 (like 0.1.0) or with a pre-release suffix (like
 * 1.2.0-beta.1) is a beta: the nav, the install section and the hero's
 * footer show a "Beta" label. From 1.0.0 on it goes by itself, and comes back
 * for each x.y.0-beta.N. The app follows the same rule in
 * app/src/lib/release.ts, and packaging/README.md explains the flow.
 */
export const STAGE = VERSION.includes("-") || Number.parseInt(VERSION.split(".")[0] ?? "", 10) < 1 ? "Beta" : "";
/** This release's page, or the list of releases before the first one. */
export const RELEASES = RELEASE?.url ?? REPO + "/releases";

/** The parts of the mouse the hero labels. x and y are on the app's drawing
 * of the MX Master 4 (app/src/components/mouse/models.ts), ly is where the
 * label's leader line ends. The labels on the left run side wheel, panel,
 * then back and forward, so no two leader lines cross. */
const PART_SPOTS = [
  { name: "Main wheel", note: "Line by line, or a free spin.", x: 265, y: 132, ly: 92, side: "r" },
  { name: "Left and right click", note: "Different in every app, if you like.", x: 335, y: 118, ly: 152, side: "r" },
  { name: "Wheel mode button", note: "Flip between clicky and smooth.", x: 265, y: 240, ly: 212, side: "r" },
  { name: "Side wheel", note: "Scroll sideways or zoom.", x: 159, y: 283, ly: 240, side: "l" },
  { name: "Back and forward", note: "Undo, redo, or anything.", x: 133, y: 321, ly: 372, side: "l" },
  { name: "Haptic thumb pad", note: "Hold for the action ring. Feel every step.", x: 82, y: 292, ly: 310, side: "l" },
] as const;

/** The same parts, placed on the hero: the drawing sits at (260, 20), scaled by 0.9. */
export const PARTS = PART_SPOTS.map((p) => {
  const [bx, by] = toBox(p.x, p.y);
  return { ...p, x: +(260 + bx * 0.9).toFixed(1), y: +(20 + by * 0.9).toFixed(1) };
});

export const NAV = [
  ["#preview", "preview", "The app"],
  ["#ring", "ring", "Action ring"],
  ["#profiles", "profiles", "Per-app"],
  ["#get", "get", "Install"],
  ["#faq", "faq", "FAQ"],
] as const;

/** The preview's tabs. Sync is only a screen so far: the service isn't built. */
export const SHOTS: { id: Scr; name: string; d: string; soon?: boolean }[] = [
  { id: "overview", name: "Overview", d: "M12 3a6 6 0 0 1 6 6v6a6 6 0 0 1-12 0V9a6 6 0 0 1 6-6zM12 7v3" },
  { id: "buttons", name: "Buttons", d: "M7 4l11 7-5.2 1.3L10.5 18zM4 4l1.5 1.5M4 9h2M9 4v2" },
  { id: "ring", name: "Action ring", d: "M12 3.5a8.5 8.5 0 1 0 0 17a8.5 8.5 0 1 0 0-17zM12 10a2 2 0 1 0 0 4a2 2 0 1 0 0-4z" },
  { id: "apps", name: "App profiles", d: "M4 4h7v7H4zM13 4h7v7h-7zM4 13h7v7H4zM13 13h7v7h-7z" },
  { id: "sync", name: "Sync", d: "M4 12a8 8 0 0 1 14-5.3M20 12a8 8 0 0 1-14 5.3M18 3v4h-4M6 21v-4h4", soon: true },
];

/** The caption under the preview, for every screen the app can show. */
export const SHOT_NOTES: Record<Scr, [string, string]> = {
  overview: ["Overview", "Battery, pointer speed and what every button does, all at a glance."],
  buttons: ["Buttons", "Pick a control on the mouse, then choose what it does from the list of actions."],
  ring: ["Action ring", "Choose the eight shortcuts on your ring, and how it opens and runs."],
  scroll: ["Point and scroll", "Pointer speed, SmartShift and the side wheel, for every app at once."],
  haptics: ["Haptics", "How strong the taps are, and which moments get one."],
  apps: ["App profiles", "Any app can change any button, and HeyMouse switches as you move between apps."],
  sync: ["Sync, coming soon", "Your whole setup on every computer you use. You can already pick what gets copied. The copying itself comes later."],
  settings: ["Settings", "Starting at login, the top bar icon, light or dark, the GNOME extension and updates."],
};

/** The ring demo's eight slots: things a ring slot can run (a shortcut, a media key or a command). */
export const SLOTS = [
  { name: "Show all windows", done: "Showing all your windows", d: "M4 4h7v7H4zM13 4h7v7h-7zM4 13h7v7H4zM13 13h7v7h-7z" },
  { name: "Screenshot", done: "Screenshot copied", d: "M4 8V4h4M16 4h4v4M20 16v4h-4M8 20H4v-4M9 12h6M12 9v6" },
  { name: "Show desktop", done: "Showing the desktop", d: "M3 5h18v11H3zM8 20h8M12 16v4" },
  { name: "Play or pause", done: "Music paused", d: "M8 5v14M16 5v14" },
  { name: "Next song", done: "Playing the next song", d: "M5 5l9 7-9 7zM18 5v14" },
  { name: "Mute mic", done: "Microphone muted", d: "M12 3a3 3 0 0 1 3 3v5a3 3 0 0 1-6 0V6a3 3 0 0 1 3-3zM5 11a7 7 0 0 0 14 0M12 18v3M4 4l16 16" },
  { name: "Paste", done: "Pasted", d: "M9 4h6v3H9zM7 5.5H5.5V20h13V5.5H17M9 12h6M9 16h4" },
  { name: "Lock screen", done: "Screen locked", d: "M6 11h12v9H6zM8 11V8a4 4 0 0 1 8 0v3" },
];

/** The haptic strengths the service offers (crates/hidpp/src/features/haptics.rs). */
export const LEVELS = ["Off", "Subtle", "Medium", "Strong"];

/** Per-app demo. App profiles follow the app in front on GNOME (with the
 * HeyMouse extension) and on X11 desktops; site profiles wait for the
 * browser add-on, so every example here is a desktop app. */
export const APPS = [
  { name: "GIMP", mono: "Gi", hint: "Design", desk: "GNOME", rows: ["Zoom in and out", "Undo", "Redo", "Pan while held"] },
  { name: "VS Code", mono: "VS", hint: "Code", desk: "Cinnamon", rows: ["Switch tabs", "Go back", "Go forward", "Open the command list"] },
  { name: "Blender", mono: "Bl", hint: "3D", desk: "KDE Plasma on X11", rows: ["Scrub the timeline", "Undo", "Redo", "Orbit while held"] },
  { name: "Firefox", mono: "Ff", hint: "Web", desk: "Xfce", rows: ["Switch tabs", "Previous page", "Next page", "Close the tab"] },
  { name: "Terminal", mono: "Tm", hint: "Shell", desk: "GNOME", rows: ["Scroll back", "Copy", "Paste", "New window"] },
];
export const CONTROLS = ["Side wheel", "Back button", "Forward button", "Thumb pad"];

export type SyncState = "synced" | "behind" | "new" | "syncing";
export const SYNC_START: SyncState[] = ["synced", "behind", "new"];
export const MACH = [
  { name: "Work laptop", os: "Ubuntu", icon: "M4 6h16v10H4zM2 19h20" },
  { name: "Home desktop", os: "Fedora", icon: "M3 4h18v12H3zM8 20h8M12 16v4" },
  { name: "Travel laptop", os: "Debian", icon: "M5 7h14v9H5zM3 19h18" },
];
export const STATUS: Record<SyncState, string> = {
  synced: "Up to date",
  behind: "2 changes waiting",
  new: "Not set up yet",
  syncing: "Copying your setup…",
};

/**
 * Packages come from the newest GitHub release (packaging/build.sh makes
 * them). Before a release has them, the names are what the release will hold
 * and `url` is empty, so the page says they're coming soon.
 */
const DEB = RELEASE?.deb ?? { name: `heymouse_${VERSION}_amd64.deb`, url: "" };
const RPM = RELEASE?.rpm ?? { name: `heymouse-${VERSION.replace("-", "~")}-1.x86_64.rpm`, url: "" };
export const DISTROS = [
  { name: "Ubuntu, Debian", cmd: `sudo apt install ./${DEB.name}`, file: DEB.name, url: DEB.url },
  { name: "Fedora", cmd: `sudo dnf install ./${RPM.name}`, file: RPM.name, url: RPM.url },
  { name: "Other Linux", cmd: `git clone ${REPO}.git`, file: "", url: "" },
];

export const FAQ: [string, string][] = [
  [
    "Does it work on Wayland?",
    "Yes. HeyMouse works on Wayland and on X11. On GNOME, a small extension that comes with HeyMouse tells it which app is in front and draws the action ring. On other desktops, app profiles work on X11.",
  ],
  ["How much does it cost?", "HeyMouse is free to download from GitHub today. Pricing isn\u2019t set yet."],
  [
    "Which mice does it support?",
    "Logitech mice that connect with a Bolt or Unifying receiver, or over Bluetooth. The MX Master 4 and MX Master 3 have their own drawing with every control; other mice get a simpler view. Haptic clicks need a mouse with a haptic thumb pad, like the MX Master 4.",
  ],
  [
    "Anything to do after installing?",
    "On GNOME, HeyMouse turns its extension on the first time you open it. Log out and back in once to finish. The Settings screen in HeyMouse shows whether it\u2019s on.",
  ],
  ["Do I need an account?", "No. Everything HeyMouse does today works on your computer, with no account. Sync between computers isn\u2019t built yet."],
  ["Can I use it next to other mouse tools?", "Yes, but only one app should control the mouse at a time. HeyMouse tells you if it finds Solaar or logiops running."],
];
