// Working out what a control does in a profile, the way the service does:
// a profile keeps only what it changes, so look in it, then the profile it
// falls back to, and so on up to All apps.
import type { Config, Profile, Settings } from "./backend";

export const ALL_APPS = "all";

export type Kind = "buttons" | "gestures" | "ring";

/** The profile and the ones it falls back to, nearest first, ending with All apps. */
export function chain(config: Config, id: string): string[] {
  const out: string[] = [];
  let current: string | undefined = config.profiles[id] ? id : ALL_APPS;
  while (current && !out.includes(current)) {
    out.push(current);
    if (current === ALL_APPS) break;
    current = config.profiles[current]?.parent ?? ALL_APPS;
  }
  return out;
}

export type Resolved = {
  /** The binding in force, or null when nothing in the chain sets one. */
  binding: string | null;
  /** The profile it comes from. */
  from: string | null;
};

export function resolve(config: Config, profile: string, kind: Kind, slot: string): Resolved {
  for (const id of chain(config, profile)) {
    const b = config.profiles[id]?.[kind]?.[slot];
    if (b !== undefined) return { binding: b, from: id };
  }
  return { binding: null, from: null };
}

/**
 * Whether `profile` has its own setting for the slot: set in an app profile
 * itself, or changed from how HeyMouse comes in All apps.
 */
export function isChanged(settings: Settings, profile: string, kind: Kind, slot: string): boolean {
  const own = settings.config.profiles[profile]?.[kind]?.[slot];
  if (own === undefined) return false;
  if (profile !== ALL_APPS) return true;
  return own !== settings.defaults[kind]?.[slot];
}

/** What the profile would do without its own setting. */
export function fallback(settings: Settings, profile: string, kind: Kind, slot: string): string | null {
  if (profile === ALL_APPS) return settings.defaults[kind]?.[slot] ?? null;
  const parent = settings.config.profiles[profile]?.parent ?? ALL_APPS;
  return resolve(settings.config, parent, kind, slot).binding;
}

/** A name for people. A shortcut nobody has named is shown as its keys. */
export function label(settings: Settings, binding: string | null): string {
  if (binding === null) return "Not set";
  const known = settings.labels[binding];
  if (known) return known;
  if (binding.startsWith("key:")) return binding.slice(4);
  if (binding.startsWith("run:")) return `Run ${binding.slice(4).trim()}`;
  return binding;
}

/** The keys of a shortcut binding, for key caps. */
export function keysOf(binding: string | null): string[] {
  return binding?.startsWith("key:") ? binding.slice(4).split("+") : [];
}

export function profileName(settings: Settings, id: string): string {
  return id === ALL_APPS ? "All apps" : (settings.config.profiles[id]?.name ?? id);
}

/** All apps first, then the others by name. */
export function profileIds(settings: Settings): string[] {
  const others = Object.entries(settings.config.profiles)
    .filter(([id]) => id !== ALL_APPS)
    .sort(([, a], [, b]) => a.name.localeCompare(b.name))
    .map(([id]) => id);
  return [ALL_APPS, ...others];
}

export type { Profile };
