import type { IconName } from "@/components/icon";

export type ScreenId = "overview" | "buttons" | "ring" | "scroll" | "haptics" | "apps" | "sync" | "settings";

/** What to open on arrival when one screen links to another. */
export type Focus = { control?: string; profile?: string };
export type Navigate = (id: ScreenId, focus?: Focus) => void;

export type ScreenInfo = {
  id: ScreenId;
  label: string;
  icon: IconName;
  title: string;
  subtitle: string;
  /** Needs a mouse to show anything; without one the window shows the search screen. */
  needsMouse: boolean;
};

// Titles and subtitles from the HeyMouse app design.
export const SCREENS: Record<ScreenId, ScreenInfo> = {
  overview: { id: "overview", label: "Overview", icon: "mouse", title: "Your mouse", subtitle: "Everything at a glance", needsMouse: true },
  buttons: { id: "buttons", label: "Buttons", icon: "buttons", title: "Buttons", subtitle: "Pick a control, then choose what it does", needsMouse: true },
  ring: { id: "ring", label: "Action ring", icon: "ring", title: "Action ring", subtitle: "Eight shortcuts around your pointer", needsMouse: true },
  scroll: { id: "scroll", label: "Point and scroll", icon: "scroll", title: "Point and scroll", subtitle: "Applies to every app", needsMouse: true },
  haptics: { id: "haptics", label: "Haptics", icon: "haptics", title: "Haptics", subtitle: "Small taps you feel through the haptic panel", needsMouse: true },
  apps: { id: "apps", label: "Apps", icon: "apps", title: "App profiles", subtitle: "HeyMouse switches profiles when you change apps", needsMouse: false },
  sync: { id: "sync", label: "Sync", icon: "sync", title: "Sync", subtitle: "The same setup on every computer you use", needsMouse: false },
  settings: { id: "settings", label: "Settings", icon: "settings", title: "Settings", subtitle: "How HeyMouse runs on this computer", needsMouse: false },
};

export const NAV: { label: string; items: ScreenId[] }[] = [
  { label: "Mouse", items: ["overview", "buttons", "ring", "scroll", "haptics"] },
  { label: "Profiles", items: ["apps"] },
  { label: "This computer", items: ["sync", "settings"] },
];
