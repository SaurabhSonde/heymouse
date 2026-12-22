// How the window reads from the HeyMouse service. Inside the app this goes
// through the Rust layer (src-tauri/src/service.rs). In a plain browser,
// for working on the design, it uses demo data instead; add `?demo=nomouse`,
// `?demo=noservice` or `?demo=connected` to the address to pick one.
import { invoke, isTauri } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import demoSettingsJson from "./demo-settings.json";

export type Device = {
  id: string;
  name: string;
  connection: string;
  battery: number | null;
};

export type Snapshot = {
  running: boolean;
  version: string;
  devices: Device[];
  conflicts: string[];
  activeProfile: string;
};

export type Checks = {
  receivers: string[];
  found: number;
  permission: boolean | null;
};

export type ButtonEvent = { device: string; control: number; pressed: boolean };

/** One changeable button and what it does in the profile in use. */
export type ButtonSetting = { slot: string; control: number | null; action: string };

/** The settings the Overview shows, as seen from the profile in use. */
export type Summary = {
  dpi: number;
  scrollMode: "smartshift" | "ratchet" | "free";
  haptics: "off" | "subtle" | "medium" | "strong";
  /** Profiles besides All apps. */
  appProfiles: number;
  appNames: string[];
  /** Action ring slots with something on them. */
  ringSlots: number;
  /** Gesture directions with something on them. */
  gestures: number;
  buttons: ButtonSetting[];
};

/** A profile as the settings file keeps it: only what it changes. */
export type Profile = {
  name: string;
  kind: "all" | "app" | "site";
  match?: string;
  parent?: string;
  buttons?: Record<string, string>;
  gestures?: Record<string, string>;
  ring?: Record<string, string>;
};

/** The settings file, as data. Bindings are in their text form, like `key:Ctrl+C`. */
export type HapticPattern = "tick" | "double-tick" | "bump" | "buzz" | "ramp-up" | "heartbeat";
export type HapticEventName = "ring" | "gesture" | "scroll_mode" | "low_battery" | "notifications";
export type Config = {
  version: number;
  pointer: { dpi: number; acceleration: boolean };
  scroll: {
    mode: "smartshift" | "ratchet" | "free";
    smartshift_threshold: number;
    natural: boolean;
    speed: number;
    smooth: boolean;
  };
  thumb_wheel: { speed: number; inverted: boolean };
  haptics: {
    strength: "off" | "subtle" | "medium" | "strong";
    events: Record<HapticEventName, { on: boolean; pattern: HapticPattern }>;
  };
  profiles: Record<string, Profile>;
};

/** One thing a control can be set to, as the action picker lists it. */
export type Choice = { binding: string; label: string; keys: string[] };
export type ChoiceGroup = { name: string; choices: Choice[] };

/** Everything the screens that change settings need. */
export type Settings = {
  config: Config;
  /** A name for people for every binding in the file and in the catalog. */
  labels: Record<string, string>;
  catalog: ChoiceGroup[];
  /** All apps as HeyMouse comes, for "back to default". */
  defaults: Profile;
  activeProfile: string;
};

/** One change, made on the service's latest settings. A null binding goes back to what the profile falls back to. */
export type Edit =
  | { kind: "button"; profile: string; slot: string; binding: string | null }
  | { kind: "gesture"; profile: string; slot: string; binding: string | null }
  | { kind: "ring"; profile: string; slot: string; binding: string | null }
  /** One setting that holds for every app, by its path in the file, like `haptics.events.ring.on`. */
  | { kind: "setting"; path: string; value: string | number | boolean }
  /** A new app profile, falling back to All apps. Starts with HeyMouse's preset for the app, if it has one. */
  | { kind: "addProfile"; name: string; match: string }
  /** Removes a profile; profiles that fell back to it fall back to its parent. */
  | { kind: "removeProfile"; profile: string };

/** An app with a launcher on this computer, for adding a profile. */
export type InstalledApp = {
  /** What a new profile for it matches: the id HeyMouse sees for its windows. */
  id: string;
  /** The launcher's desktop file id, like `org.gnome.Ptyxis.desktop`. */
  desktopId: string;
  name: string;
  /** The launcher's icon, to ask `appIcon` for. */
  icon: string | null;
  /** The preset a new profile starts with, if HeyMouse has one. */
  preset: string | null;
  /** The profile that already covers it. */
  profile: string | null;
  /** Its place among the apps used lately, newest first. */
  recent: number | null;
};

/** The settings app's own choices. */
export type Prefs = { tray: boolean };

/** Whether the service starts at login. Only an installed service can be switched. */
export type LoginStart = { available: boolean; enabled: boolean };

/** The desktop's pointer acceleration. Unavailable on desktops that keep it their own way. */
export type Acceleration = { available: boolean; on: boolean };

/** The desktop, and who tells HeyMouse which app is in front. */
export type Desktop = {
  /** The system's name, like "Ubuntu 24.04.1 LTS", or empty. */
  os: string;
  /** "wayland", "x11" or empty. */
  session: string;
  /** GNOME's version, or empty off GNOME. */
  gnome: string;
  extensionInstalled: boolean;
  /** GNOME's settings have the extension turned on. On Wayland it runs from the next login. */
  extensionEnabled: boolean;
  /** "gnome-shell", "x11" or empty when nobody has reported yet. */
  focusSource: string;
};

export interface Backend {
  snapshot(): Promise<Snapshot>;
  /** Starts the service if it's installed and off. */
  startService(): Promise<void>;
  checks(): Promise<Checks>;
  /** The settings, or null while the service isn't running. */
  summary(): Promise<Summary | null>;
  /** The whole settings file, or null while the service isn't running. */
  settings(): Promise<Settings | null>;
  /** Makes one change and returns the settings as they are now. Rejects with a message for people. */
  edit(edit: Edit): Promise<Settings>;
  openBluetoothSettings(): Promise<void>;
  playHaptic(pattern: HapticPattern): Promise<void>;
  /** Every app with a launcher, by name. Rejects with a message for people. */
  installedApps(): Promise<InstalledApp[]>;
  /** A launcher's icon as a `data:` URL, or null when there's none to draw. */
  appIcon(icon: string): Promise<string | null>;
  prefs(): Promise<Prefs>;
  /** Shows or hides the top bar icon, and keeps the choice. */
  setTray(on: boolean): Promise<Prefs>;
  /** False when this computer can't show a top bar icon. */
  trayAvailable(): Promise<boolean>;
  loginStart(): Promise<LoginStart>;
  /** Rejects with a message for people when systemctl refuses. */
  setLoginStart(on: boolean): Promise<LoginStart>;
  desktop(): Promise<Desktop>;
  /** The desktop's pointer acceleration, for every mouse. */
  acceleration(): Promise<Acceleration>;
  /** Rejects with a message for people when the desktop refuses. */
  setAcceleration(on: boolean): Promise<Acceleration>;
  /** Turns the HeyMouse GNOME Shell extension on in GNOME's settings. */
  enableExtension(): Promise<void>;
  /** A made-up sync state to show, for screenshots; empty in the real app. */
  syncPreview(): Promise<string>;
  /** Plain text for a bug report. */
  deviceReport(): Promise<string>;
  openPage(which: "source" | "releases"): Promise<void>;
  /** Calls back whenever the snapshot may have changed. Returns an unsubscribe. */
  onChanged(cb: () => void): () => void;
  onButton(cb: (e: ButtonEvent) => void): () => void;
}

function subscribe<T>(event: string, cb: (payload: T) => void): () => void {
  let stop: (() => void) | undefined;
  let stopped = false;
  void listen<T>(event, (e) => cb(e.payload)).then((un) => {
    if (stopped) un();
    else stop = un;
  });
  return () => {
    stopped = true;
    stop?.();
  };
}

const app: Backend = {
  snapshot: () => invoke<Snapshot>("snapshot"),
  startService: () => invoke<void>("start_service"),
  checks: () => invoke<Checks>("checks"),
  summary: () => invoke<Summary | null>("summary"),
  settings: () => invoke<Settings | null>("settings"),
  edit: (edit) => invoke<Settings>("edit", { edit }),
  openBluetoothSettings: () => invoke<void>("open_bluetooth_settings"),
  playHaptic: (pattern) => invoke<void>("play_haptic", { pattern }),
  installedApps: () => invoke<InstalledApp[]>("installed_apps"),
  appIcon: (icon) => invoke<string | null>("app_icon", { icon }),
  prefs: () => invoke<Prefs>("get_prefs"),
  setTray: (on) => invoke<Prefs>("set_tray", { on }),
  trayAvailable: () => invoke<boolean>("tray_available"),
  loginStart: () => invoke<LoginStart>("login_start"),
  setLoginStart: (on) => invoke<LoginStart>("set_login_start", { on }),
  desktop: () => invoke<Desktop>("desktop_info"),
  acceleration: () => invoke<Acceleration>("pointer_acceleration"),
  setAcceleration: (on) => invoke<Acceleration>("set_pointer_acceleration", { on }),
  enableExtension: () => invoke<void>("enable_extension"),
  syncPreview: () => invoke<string>("sync_preview"),
  deviceReport: () => invoke<string>("device_report"),
  openPage: (which) => invoke<void>("open_page", { which }),
  onChanged: (cb) => subscribe<string>("heymouse://changed", () => cb()),
  onButton: (cb) => subscribe<ButtonEvent>("heymouse://button", cb),
};

const demoDevice: Device = { id: "demo", name: "MX Master 4", connection: "Bluetooth", battery: 85 };

const demoSummary: Summary = {
  dpi: 1600,
  scrollMode: "smartshift",
  haptics: "medium",
  appProfiles: 3,
  appNames: ["Firefox", "Files", "VS Code"],
  ringSlots: 8,
  gestures: 5,
  buttons: [
    { slot: "right", control: 0x51, action: "Right click" },
    { slot: "middle", control: 0x52, action: "Middle click" },
    { slot: "mode-shift", control: 0xc4, action: "Change scroll mode" },
    { slot: "thumb-wheel", control: null, action: "Horizontal scroll" },
    { slot: "forward", control: 0x56, action: "Forward" },
    { slot: "back", control: 0x53, action: "Back" },
    { slot: "haptic-panel", control: 0x1a0, action: "Action ring" },
    { slot: "gesture", control: 0xc3, action: "Gestures" },
  ],
};

// Launchers as on a fresh Ubuntu with a few apps added, for the add list.
const demoLaunchers: [string, string, string?][] = [
  ["org.gnome.Ptyxis", "Terminal", "Terminal"],
  ["slack_slack", "Slack", "Slack"],
  ["md.obsidian.Obsidian", "Obsidian"],
  ["code", "Visual Studio Code", "VS Code"],
  ["firefox_firefox", "Firefox", "Browser"],
  ["google-chrome", "Google Chrome", "Browser"],
  ["org.gnome.Nautilus", "Files"],
  ["org.gnome.TextEditor", "Text Editor"],
  ["org.gnome.Calculator", "Calculator"],
  ["org.gnome.Calendar", "Calendar"],
  ["org.gnome.Settings", "Settings"],
  ["org.gnome.Software", "App Center"],
  ["org.gnome.Characters", "Characters"],
  ["org.gnome.clocks", "Clocks"],
  ["org.gnome.Loupe", "Image Viewer"],
  ["org.gnome.Papers", "Document Viewer"],
  ["org.gnome.Snapshot", "Camera"],
  ["org.gnome.baobab", "Disk Usage Analyzer"],
  ["org.gnome.DiskUtility", "Disks"],
  ["org.gnome.SystemMonitor", "System Monitor"],
  ["org.gnome.Weather", "Weather"],
  ["libreoffice-writer", "LibreOffice Writer"],
  ["libreoffice-calc", "LibreOffice Calc"],
  ["libreoffice-impress", "LibreOffice Impress"],
  ["thunderbird_thunderbird", "Thunderbird Mail"],
  ["org.gimp.GIMP", "GNU Image Manipulation Program"],
  ["org.inkscape.Inkscape", "Inkscape"],
  ["org.videolan.VLC", "VLC media player"],
  ["spotify_spotify", "Spotify"],
  ["com.discordapp.Discord", "Discord"],
  ["docker-desktop", "Docker Desktop"],
  ["org.remmina.Remmina", "Remmina"],
  ["org.gnome.seahorse.Application", "Passwords and Keys"],
  ["yelp", "Help"],
];
const demoRecentIds = ["org.gnome.Ptyxis", "code", "slack_slack", "md.obsidian.Obsidian", "firefox_firefox"];

function demoApps(s: Settings): InstalledApp[] {
  // As the service matches: lower-cased, on the whole id or its last dotted part.
  const last = (x: string) => x.split(".").pop()!;
  const fits = (a: string, b: string) => a === b || last(a) === b || last(b) === a;
  const covered = (id: string) =>
    Object.entries(s.config.profiles).find(
      ([, p]) => p.kind === "app" && !!p.match && fits(p.match.toLowerCase(), id.toLowerCase()),
    )?.[0] ?? null;
  return demoLaunchers
    .map(([id, name, preset]) => ({
      id,
      desktopId: `${id}.desktop`,
      name,
      icon: null,
      preset: preset ?? null,
      profile: covered(id),
      recent: demoRecentIds.includes(id) ? demoRecentIds.indexOf(id) : null,
    }))
    .sort((a, b) => a.name.localeCompare(b.name));
}

// Made by `cargo run --example demo_settings` in src-tauri.
let demoSettings = demoSettingsJson as unknown as Settings;

/** Roughly what the service does with an edit, for working on the design in a browser. */
function demoEdit(s: Settings, e: Edit): Settings {
  const next: Settings = structuredClone(s);
  if (e.kind === "addProfile") {
    const base = e.match.split(".").pop()!.toLowerCase().replace(/[^a-z0-9]+/g, "-") || "app";
    let id = base;
    for (let n = 2; next.config.profiles[id]; n++) id = `${base}-${n}`;
    next.config.profiles[id] = { name: e.name, kind: "app", match: e.match };
    return next;
  }
  if (e.kind === "removeProfile") {
    const gone = next.config.profiles[e.profile];
    if (!gone || e.profile === "all") throw new Error("All apps can't be removed");
    for (const p of Object.values(next.config.profiles)) if (p.parent === e.profile) p.parent = gone.parent;
    delete next.config.profiles[e.profile];
    return next;
  }
  if (e.kind === "setting") {
    const keys = e.path.split(".");
    const last = keys.pop()!;
    let node = next.config as unknown as Record<string, unknown>;
    for (const k of keys) node = node[k] as Record<string, unknown>;
    node[last] = e.value;
    return next;
  }
  const key = e.kind === "button" ? "buttons" : e.kind === "gesture" ? "gestures" : "ring";
  const profile = next.config.profiles[e.profile];
  const map = (profile[key] ??= {});
  const fallback = e.profile === "all" ? next.defaults[key]?.[e.slot] : undefined;
  const value = e.binding ?? fallback;
  if (value === undefined) delete map[e.slot];
  else map[e.slot] = value;
  if (e.binding && !next.labels[e.binding]) next.labels[e.binding] = e.binding.replace(/^key:/, "");
  return next;
}

let demoPrefs: Prefs = { tray: true };
let demoLogin: LoginStart = { available: true, enabled: true };
let demoAccel: Acceleration = { available: true, on: false };

function demo(): Backend {
  const which = new URLSearchParams(location.search).get("demo") ?? "connected";
  const running = which !== "noservice";
  // ?ext=off or ?ext=pending shows the extension turned off, or turned on
  // and waiting for a log out.
  let demoExt = new URLSearchParams(location.search).get("ext") ?? "on";
  const snap: Snapshot = {
    running,
    version: running ? "0.1.0" : "",
    devices: which === "connected" ? [demoDevice] : [],
    conflicts: [],
    activeProfile: running ? "All apps" : "",
  };
  return {
    snapshot: async () => snap,
    startService: async () => {},
    checks: async () => ({ receivers: [], found: which === "connected" ? 1 : 0, permission: which === "connected" ? true : null }),
    summary: async () => (running ? demoSummary : null),
    settings: async () => (running ? demoSettings : null),
    edit: async (e) => {
      demoSettings = demoEdit(demoSettings, e);
      return demoSettings;
    },
    openBluetoothSettings: async () => {},
    playHaptic: async () => {},
    installedApps: async () => {
      if (!running) throw new Error("HeyMouse isn't running.");
      return demoApps(demoSettings);
    },
    appIcon: async () => null,
    prefs: async () => demoPrefs,
    setTray: async (on) => (demoPrefs = { tray: on }),
    trayAvailable: async () => true,
    loginStart: async () => demoLogin,
    setLoginStart: async (on) => (demoLogin = { available: true, enabled: on }),
    acceleration: async () => demoAccel,
    setAcceleration: async (on) => (demoAccel = { available: true, on }),
    desktop: async () => ({
      os: "Ubuntu 25.10",
      session: "wayland",
      gnome: "50.1",
      extensionInstalled: true,
      extensionEnabled: demoExt !== "off",
      focusSource: running && demoExt === "on" ? "gnome-shell" : "",
    }),
    enableExtension: async () => {
      if (demoExt === "off") demoExt = "pending";
    },
    syncPreview: async () => new URLSearchParams(location.search).get("sync") ?? "",
    deviceReport: async () =>
      [
        "HeyMouse app  0.1.0",
        `Service       ${running ? "0.1.0" : "not running"}`,
        "System        Ubuntu 25.10",
        "Desktop       GNOME 50.1, wayland",
        `Mouse         ${which === "connected" ? "MX Master 4 (Bluetooth, 85%)" : "none"}`,
      ].join("\n") + "\n",
    openPage: async () => {},
    onChanged: () => () => {},
    onButton: () => () => {},
  };
}

export const inApp = isTauri();
export const backend: Backend = inApp ? app : demo();
