import type { Config, HapticEventName, HapticPattern } from "@/lib/backend";

export type Strength = Config["haptics"]["strength"];

/** How far the drawn wave swings at each strength, as in the app design. */
export const AMPLITUDE: Record<Strength, number> = { off: 0, subtle: 0.34, medium: 0.64, strong: 0.94 };

export const STRENGTHS: { value: Strength; label: string }[] = [
  { value: "off", label: "Off" },
  { value: "subtle", label: "Subtle" },
  { value: "medium", label: "Medium" },
  { value: "strong", label: "Strong" },
];

type Envelope = "decay" | "half" | "swell" | "ramp" | "flat";
/** One burst: where it starts and ends (0 to 1), how many swings, and its shape. */
type Burst = [start: number, end: number, cycles: number, shape: Envelope];

export const PATTERNS: { id: HapticPattern; name: string; bursts: Burst[] }[] = [
  { id: "tick", name: "Tick", bursts: [[0.08, 0.34, 6, "decay"]] },
  { id: "double-tick", name: "Double tick", bursts: [[0.06, 0.27, 6, "decay"], [0.38, 0.59, 6, "decay"]] },
  { id: "bump", name: "Bump", bursts: [[0.08, 0.66, 2, "swell"]] },
  { id: "buzz", name: "Buzz", bursts: [[0.06, 0.82, 22, "flat"]] },
  { id: "ramp-up", name: "Ramp up", bursts: [[0.06, 0.86, 10, "ramp"]] },
  {
    id: "heartbeat",
    name: "Heartbeat",
    bursts: [[0.06, 0.24, 5, "decay"], [0.3, 0.46, 5, "half"], [0.64, 0.82, 5, "decay"]],
  },
];

export const patternName = (id: HapticPattern) => PATTERNS.find((p) => p.id === id)?.name ?? id;

const envelope = (shape: Envelope, u: number) => {
  switch (shape) {
    case "decay":
      return Math.exp(-4.5 * u);
    case "half":
      return 0.6 * Math.exp(-4.5 * u);
    case "swell":
      return Math.sin(Math.PI * u);
    case "ramp":
      return u;
    case "flat":
      return Math.min(1, u * 8, (1 - u) * 8);
  }
};

/** An SVG path of the pattern, `w` by `h`, drawn with `n` steps. A flat line at amplitude 0. */
export function wave(id: HapticPattern, amp: number, w: number, h: number, n: number): string {
  const mid = h / 2;
  if (!amp) return `M0 ${mid}L${w} ${mid}`;
  const bursts = PATTERNS.find((p) => p.id === id)?.bursts ?? PATTERNS[0].bursts;
  let d = "";
  for (let i = 0; i <= n; i++) {
    const t = i / n;
    let y = 0;
    for (const [start, end, cycles, shape] of bursts) {
      if (t < start || t > end) continue;
      const u = (t - start) / (end - start);
      y += envelope(shape, u) * Math.sin(2 * Math.PI * cycles * u);
    }
    d += `${i ? "L" : "M"}${(t * w).toFixed(1)} ${(mid - y * amp * (mid - 4)).toFixed(1)}`;
  }
  return d;
}

/** The moments the mouse can tap, in the order the screen lists them. */
export const EVENTS: { id: HapticEventName; name: string; detail: string; later?: boolean }[] = [
  { id: "ring", name: "Moving around the action ring", detail: "One tap for each slot you pass" },
  { id: "gesture", name: "Gestures", detail: "When a swipe is recognised" },
  { id: "scroll_mode", name: "Scroll mode changes", detail: "Clicking into free spin and back" },
  { id: "low_battery", name: "Low battery", detail: "Coming in a later version", later: true },
  { id: "notifications", name: "Notifications", detail: "Coming in a later version", later: true },
];
