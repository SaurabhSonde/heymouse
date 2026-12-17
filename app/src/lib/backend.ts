// How the window reads from the HeyMouse service. Inside the app this goes
// through the Rust layer (src-tauri/src/service.rs). In a plain browser,
// for working on the design, it uses demo data instead; add `?demo=nomouse`,
// `?demo=noservice` or `?demo=connected` to the address to pick one.
import { invoke, isTauri } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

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

export interface Backend {
  snapshot(): Promise<Snapshot>;
  checks(): Promise<Checks>;
  /** The settings, or null while the service isn't running. */
  summary(): Promise<Summary | null>;
  openBluetoothSettings(): Promise<void>;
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
  openBluetoothSettings: () => invoke<void>("open_bluetooth_settings"),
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
    openBluetoothSettings: async () => {},
    onChanged: () => () => {},
    onButton: () => () => {},
  };
}

export const inApp = isTauri();
export const backend: Backend = inApp ? app : demo();
