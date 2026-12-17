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

export interface Backend {
  snapshot(): Promise<Snapshot>;
  checks(): Promise<Checks>;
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
  openBluetoothSettings: () => invoke<void>("open_bluetooth_settings"),
  onChanged: (cb) => subscribe<string>("heymouse://changed", () => cb()),
  onButton: (cb) => subscribe<ButtonEvent>("heymouse://button", cb),
};

const demoDevice: Device = { id: "demo", name: "MX Master 4", connection: "Bluetooth", battery: 85 };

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
    openBluetoothSettings: async () => {},
    onChanged: () => () => {},
    onButton: () => () => {},
  };
}

export const inApp = isTauri();
export const backend: Backend = inApp ? app : demo();
