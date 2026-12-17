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

/** An app used on this computer lately that has no profile yet. */
export type RecentApp = {
  /** The app id or window class the profile will match. */
  id: string;
  name: string;
  /** The preset the new profile starts with, if HeyMouse has one. */
  preset: string | null;
};

export interface Backend {
  snapshot(): Promise<Snapshot>;
  checks(): Promise<Checks>;
  /** The settings, or null while the service isn't running. */
  summary(): Promise<Summary | null>;
  /** The whole settings file, or null while the service isn't running. */
  settings(): Promise<Settings | null>;
  /** Makes one change and returns the settings as they are now. Rejects with a message for people. */
  edit(edit: Edit): Promise<Settings>;
  openBluetoothSettings(): Promise<void>;
  playHaptic(pattern: HapticPattern): Promise<void>;
  /** Apps used lately that have no profile yet, newest first. */
  recentApps(): Promise<RecentApp[]>;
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
  checks: () => invoke<Checks>("checks"),
  summary: () => invoke<Summary | null>("summary"),
  settings: () => invoke<Settings | null>("settings"),
  edit: (edit) => invoke<Settings>("edit", { edit }),
  openBluetoothSettings: () => invoke<void>("open_bluetooth_settings"),
  playHaptic: (pattern) => invoke<void>("play_haptic", { pattern }),
  recentApps: () => invoke<RecentApp[]>("recent_apps"),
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

let demoRecent: RecentApp[] = [
  { id: "org.gnome.Ptyxis", name: "Terminal", preset: "Terminal" },
  { id: "slack", name: "Slack", preset: "Slack" },
  { id: "md.obsidian.Obsidian", name: "Obsidian", preset: null },
];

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
    demoRecent = demoRecent.filter((a) => a.id !== e.match);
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

function demo(): Backend {
  const which = new URLSearchParams(location.search).get("demo") ?? "connected";
  const running = which !== "noservice";
  const snap: Snapshot = {
    running,
    version: running ? "0.1.0" : "",
    devices: which === "connected" ? [demoDevice] : [],
    conflicts: [],
    activeProfile: running ? "All apps" : "",
  };
  return {
    snapshot: async () => snap,
    checks: async () => ({ receivers: [], found: which === "connected" ? 1 : 0, permission: which === "connected" ? true : null }),
    summary: async () => (running ? demoSummary : null),
    settings: async () => (running ? demoSettings : null),
    edit: async (e) => {
      demoSettings = demoEdit(demoSettings, e);
      return demoSettings;
    },
    openBluetoothSettings: async () => {},
    playHaptic: async () => {},
    recentApps: async () => (running ? demoRecent : []),
    onChanged: () => () => {},
    onButton: () => () => {},
  };
}

export const inApp = isTauri();
export const backend: Backend = inApp ? app : demo();
