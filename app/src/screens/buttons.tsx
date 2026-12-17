// The Buttons screen: the connected mouse with every control labelled with
// what it does, and a side panel to change it. Pressing a real button jumps
// to it. Changes go to the profile picked at the top.
import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { ActionPicker } from "@/components/action-picker";
import { Icon, type IconName } from "@/components/icon";
import { MousePicture } from "@/components/mouse-picture";
import type { Slot } from "@/components/mouse/draw";
import { CONTROL_SLOTS, SLOT_NAMES, box, modelFor, type Model } from "@/components/mouse/models";
import { ProfileChips } from "@/components/profile-chips";
import { backend, type Device, type Edit, type Settings } from "@/lib/backend";
import { ALL_APPS, fallback, isChanged, label, profileName, resolve } from "@/lib/bindings";
import type { ScreenId } from "@/lib/screens";
import { cn } from "@/lib/utils";

// The stage is drawn in a 720 x 560 box, as in the app design, and scaled
// to the space there is. Labels sit in columns either side of the mouse.
// The drawing is shrunk a little so the label columns have room for names
// like "Change scroll mode" without cutting them short.
const STAGE_W = 740;
const STAGE_H = 560;
const MOUSE_SCALE = 0.9;
const LEFT_EDGE = 200;
const RIGHT_EDGE = STAGE_W - LEFT_EDGE;
/** Least room between two labels' centres, in screen pixels. */
const LABEL_GAP = 48;
const RIGHT_SIDE: Slot[] = ["right", "middle", "mode-shift"];

const GESTURES = ["up", "left", "press", "right", "down"] as const;
type Direction = (typeof GESTURES)[number];
const GESTURE_NAMES: Record<Direction, string> = {
  up: "Swipe up",
  down: "Swipe down",
  left: "Swipe left",
  right: "Swipe right",
  press: "Press",
};

// Where each label would like to sit, as a share of the stage's height, as
// in the app design: the top buttons' labels fan out upwards, so the three
// on the right never crowd each other. Labels are then pushed apart if they
// would overlap at the window's size.
const LABEL_Y: Partial<Record<Slot, number>> = {
  left: 0.13,
  right: 0.3,
  middle: 0.13,
  "mode-shift": 0.47,
  "thumb-wheel": 0.38,
  forward: 0.52,
  back: 0.64,
  "haptic-panel": 0.77,
  gesture: 0.9,
};

const GENERIC_NUDGE: Partial<Record<Slot, number>> = { middle: -60, right: 30 };

type Item = { slot: Slot; n: number | null; hx: number; hy: number; side: "l" | "r"; ly: number };

/** Where the drawing sits in the stage: its offset and scale, in stage units. */
function drawingBox(model: Model) {
  const [vx, vy, vw, vh] = box(model);
  const w = vw * MOUSE_SCALE;
  const h = vh * MOUSE_SCALE;
  return { vx, vy, x: (STAGE_W - w) / 2, y: (STAGE_H - h) / 2, w, h };
}

/** Places the labels: each beside its control, pushed apart so none overlap. */
function layout(model: Model, scale: number): Item[] {
  const d = drawingBox(model);
  const items: Item[] = [
    { slot: "left" as Slot, n: null, x: model.left.x, y: model.left.y },
    ...model.controls.map((c, i) => ({ slot: c.slot, n: i + 1, x: c.x, y: c.y })),
  ].map((c) => {
    const hy = (d.y + (c.y - d.vy) * MOUSE_SCALE) * scale;
    const want = LABEL_Y[c.slot];
    return {
      slot: c.slot,
      n: c.n,
      hx: (d.x + (c.x - d.vx) * MOUSE_SCALE) * scale,
      hy,
      side: RIGHT_SIDE.includes(c.slot) ? "r" : "l",
      // A plain mouse has few controls: keep each label near its control, the
      // wheel's above and the right button's below, so neither leader line
      // runs through the other control.
      ly:
        model.key === "generic" || want === undefined
          ? hy + (GENERIC_NUDGE[c.slot] ?? 0) * scale
          : want * STAGE_H * scale,
    };
  });
  const height = STAGE_H * scale;
  for (const side of ["l", "r"] as const) {
    const col = items.filter((i) => i.side === side).sort((a, b) => a.ly - b.ly);
    const top = 22;
    const bottom = height - 22;
    col.forEach((it, k) => {
      it.ly = Math.max(it.ly, top, k > 0 ? col[k - 1].ly + LABEL_GAP : top);
    });
    for (let k = col.length - 1; k >= 0; k--) {
      const limit = k === col.length - 1 ? bottom : col[k + 1].ly - LABEL_GAP;
      col[k].ly = Math.min(col[k].ly, limit);
    }
  }
  return items;
}

/** Follows the stage's width, so the drawing and labels fit the window. */
function useWidth() {
  const ref = useRef<HTMLDivElement>(null);
  const [width, setWidth] = useState(0);
  useLayoutEffect(() => {
    const el = ref.current;
    if (!el) return;
    setWidth(el.clientWidth);
    const ro = new ResizeObserver(([e]) => setWidth(Math.round(e.contentRect.width)));
    ro.observe(el);
    return () => ro.disconnect();
  }, []);
  return { ref, width };
}

/** The control pressed on the mouse now, kept lit for a moment so a tap is seen. */
function usePress(device: string, onPress: (slot: Slot) => void) {
  const [lit, setLit] = useState<Slot | null>(null);
  const timer = useRef<ReturnType<typeof setTimeout>>(undefined);
  const press = useRef(onPress);
  press.current = onPress;
  useEffect(() => {
    const stop = backend.onButton((e) => {
      if (e.device !== device) return;
      const slot = CONTROL_SLOTS[e.control];
      if (!slot) return;
      clearTimeout(timer.current);
      if (e.pressed) {
        setLit(slot);
        press.current(slot);
      } else {
        timer.current = setTimeout(() => setLit((s) => (s === slot ? null : s)), 450);
      }
    });
    return () => {
      stop();
      clearTimeout(timer.current);
    };
  }, [device]);
  return lit;
}

function Stage({
  model,
  settings,
  profile,
  selected,
  lit,
  onSelect,
}: {
  model: Model;
  settings: Settings;
  profile: string;
  selected: Slot;
  lit: Slot | null;
  onSelect: (slot: Slot) => void;
}) {
  const { ref, width } = useWidth();
  const scale = width / STAGE_W;
  const items = width > 0 ? layout(model, scale) : [];
  const d = drawingBox(model);
  const labelWidth = LEFT_EDGE * scale - 6;

  const lead = (it: Item) => {
    const ex = (it.side === "l" ? LEFT_EDGE : RIGHT_EDGE) * scale;
    const bend = ex + (it.side === "l" ? 14 : -14);
    return `M${ex},${it.ly} L${bend},${it.ly} L${it.hx},${it.hy}`;
  };

  return (
    <div ref={ref} className="relative w-full" style={{ aspectRatio: `${STAGE_W} / ${STAGE_H}` }}>
      {width > 0 && (
        <>
          {/* The drawing's own box, in the middle of the stage. */}
          <div
            className="pointer-events-none absolute"
            style={{ left: d.x * scale, top: d.y * scale, width: d.w * scale, height: d.h * scale }}
          >
            <MousePicture model={model} lit={lit} className="absolute inset-0" />
          </div>
          <svg
            className="pointer-events-none absolute inset-0 size-full overflow-visible text-ink"
            viewBox={`0 0 ${width} ${(width * STAGE_H) / STAGE_W}`}
            aria-hidden="true"
          >
            {items
              .filter((it) => it.slot !== selected)
              .map((it) => (
                <path key={it.slot} d={lead(it)} fill="none" stroke="currentColor" strokeOpacity={0.22} strokeWidth={1} />
              ))}
            {items
              .filter((it) => it.slot === selected)
              .map((it) => (
                <path key={it.slot} d={lead(it)} fill="none" stroke="currentColor" strokeOpacity={0.75} strokeWidth={1.4} />
              ))}
          </svg>
          {items.map((it) => {
            const on = it.slot === selected;
            const kind = "buttons";
            const binding = it.slot === "left" ? "click:left" : resolve(settings.config, profile, kind, it.slot).binding;
            const changed = it.slot !== "left" && isChanged(settings, profile, kind, it.slot);
            const value = it.slot === "left" ? "Always left click" : label(settings, binding);
            return (
              <div key={it.slot}>
                <button
                  type="button"
                  aria-pressed={on}
                  aria-label={`${SLOT_NAMES[it.slot]}, ${value}${changed ? ", changed" : ""}`}
                  onClick={() => onSelect(it.slot)}
                  style={{
                    left: (it.side === "l" ? LEFT_EDGE : RIGHT_EDGE) * scale,
                    top: it.ly,
                    maxWidth: labelWidth,
                  }}
                  className={cn(
                    "absolute z-[2] flex flex-col gap-0.5 rounded-[10px] px-2.5 py-1.5 transition-[background-color,box-shadow] duration-150",
                    it.side === "l" ? "-translate-x-full -translate-y-1/2 items-end text-right" : "-translate-y-1/2 items-start text-left",
                    on
                      ? "bg-card shadow-[0_0_0_1px_rgb(var(--line)/0.09),0_4px_14px_-6px_rgb(var(--shadow-rgb)/0.18)]"
                      : "hover:bg-ink/4",
                  )}
                >
                  <span className="flex max-w-full items-center gap-1.5 text-caption whitespace-nowrap text-faint">
                    {it.n !== null ? (
                      <span className="font-mono text-micro tabular-nums">{it.n}</span>
                    ) : (
                      <Icon name="info" className="size-3" />
                    )}
                    <span className="truncate">{SLOT_NAMES[it.slot]}</span>
                    {changed && <span className="size-1.5 flex-none rounded-full bg-acc" />}
                  </span>
                  <span className="max-w-full truncate text-body font-medium">{value}</span>
                </button>
                <button
                  type="button"
                  tabIndex={-1}
                  aria-hidden="true"
                  onClick={() => onSelect(it.slot)}
                  style={{ left: it.hx, top: it.hy }}
                  className={cn(
                    "absolute z-[2] flex -translate-1/2 items-center justify-center rounded-full font-mono text-[11px] font-semibold tabular-nums",
                    "transition-[transform,background-color,color,box-shadow] duration-200 ease-out-expo hover:scale-110",
                    it.n === null ? "size-4" : "size-6",
                    lit === it.slot
                      ? "bg-acc text-white shadow-[0_0_0_1px_rgb(var(--acc)),0_0_0_8px_rgb(var(--acc)/0.2)]"
                      : on
                        ? "bg-ink text-[rgb(var(--base))] shadow-[0_0_0_1px_rgb(var(--ink)),0_0_0_6px_rgb(var(--acc)/0.24),0_4px_10px_rgb(var(--shadow-rgb)/0.25)]"
                        : "bg-card text-ink shadow-[0_0_0_1px_rgb(var(--ink)/0.22),0_2px_6px_rgb(var(--shadow-rgb)/0.14)]",
                  )}
                >
                  {it.n}
                </button>
              </div>
            );
          })}
        </>
      )}
    </div>
  );
}

function Note({ icon = "info", children }: { icon?: IconName; children: React.ReactNode }) {
  return (
    <div className="flex gap-3 rounded-xl bg-ink/4 px-3.5 py-3 text-small text-sub">
      <Icon name={icon} className="mt-px size-4 flex-none" />
      <div>{children}</div>
    </div>
  );
}

function GesturePad({
  settings,
  profile,
  value,
  onChange,
}: {
  settings: Settings;
  profile: string;
  value: Direction;
  onChange: (d: Direction) => void;
}) {
  const cell = (d: Direction) => {
    const on = d === value;
    const b = resolve(settings.config, profile, "gestures", d).binding;
    const changed = isChanged(settings, profile, "gestures", d);
    return (
      <button
        key={d}
        type="button"
        aria-pressed={on}
        aria-label={`${GESTURE_NAMES[d]}: ${label(settings, b)}`}
        onClick={() => onChange(d)}
        className={cn(
          "relative flex min-h-[68px] min-w-0 flex-col items-center justify-center gap-1 rounded-xl px-1 py-2 text-center text-caption transition-[background-color,box-shadow] duration-150",
          on ? "bg-ink/3 shadow-[inset_0_0_0_1.5px_rgb(var(--ink))]" : "shadow-[inset_0_0_0_1px_rgb(var(--line)/0.08)] hover:bg-ink/3.5",
        )}
      >
        <Icon name={d} className={cn("size-4", on ? "text-acc-ink" : "text-faint")} />
        <b className="line-clamp-2 max-w-full leading-tight font-medium break-words">{label(settings, b)}</b>
        {changed && <span className="absolute top-2 right-2 size-1.5 rounded-full bg-acc" />}
      </button>
    );
  };
  const blank = (k: string) => <span key={k} aria-hidden="true" />;
  return (
    <div role="group" aria-label="Gesture direction" className="grid grid-cols-3 gap-2">
      {[blank("a"), cell("up"), blank("b"), cell("left"), cell("press"), cell("right"), blank("c"), cell("down"), blank("d")]}
    </div>
  );
}

function scopeText(settings: Settings, profile: string, kind: "buttons" | "gestures", slot: string): string {
  const name = profileName(settings, profile);
  if (profile === ALL_APPS) return "For all apps";
  if (isChanged(settings, profile, kind, slot)) return `For ${name} only`;
  const parent = settings.config.profiles[profile]?.parent ?? ALL_APPS;
  return `Same as ${profileName(settings, parent)}`;
}

function Inspector({
  model,
  settings,
  profile,
  slot,
  onEdit,
  onNavigate,
}: {
  model: Model;
  settings: Settings;
  profile: string;
  slot: Slot;
  onEdit: (e: Edit) => Promise<void>;
  onNavigate: (id: ScreenId) => void;
}) {
  const [direction, setDirection] = useState<Direction>("press");
  // For a button set to Gestures: whether the list changes a direction or the button itself.
  const [target, setTarget] = useState<"direction" | "button">("direction");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    setTarget("direction");
    setError(null);
  }, [slot, profile]);

  const n = model.controls.findIndex((c) => c.slot === slot) + 1;
  const button = slot === "left" ? null : resolve(settings.config, profile, "buttons", slot).binding;
  const gestures = button === "gestures";
  const editing: "buttons" | "gestures" = gestures && target === "direction" ? "gestures" : "buttons";
  const key = editing === "gestures" ? direction : slot;
  const value = editing === "gestures" ? resolve(settings.config, profile, "gestures", direction).binding : button;
  const changed = slot !== "left" && isChanged(settings, profile, editing, key);
  const back = fallback(settings, profile, editing, key);

  const run = async (binding: string | null) => {
    setBusy(true);
    setError(null);
    try {
      await onEdit({ kind: editing === "gestures" ? "gesture" : "button", profile, slot: key, binding });
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  };

  const title = slot === "left" ? "Left click" : editing === "gestures" ? label(settings, value) : label(settings, button);
  const eyebrow = editing === "gestures" ? `${SLOT_NAMES[slot]} · ${GESTURE_NAMES[direction]}` : SLOT_NAMES[slot];

  return (
    <aside
      aria-label="What the control does"
      className="flex max-h-[34rem] min-h-0 flex-1 flex-col overflow-hidden rounded-xl bg-card @min-[54rem]:max-h-none shadow-[0_0_0_1px_rgb(var(--line)/0.07),0_1px_2px_rgb(var(--shadow-rgb)/0.04),0_12px_32px_-18px_rgb(var(--shadow-rgb)/0.25)]"
    >
      <div className="flex-none px-4 pt-4 pb-3">
        <div className="flex items-center gap-3">
          <span className="flex size-8 flex-none items-center justify-center rounded-[10px] bg-ink font-mono text-meta font-semibold text-[rgb(var(--base))]">
            {slot === "left" ? <Icon name="info" className="size-4" /> : n}
          </span>
          <div className="min-w-0">
            <div className="truncate text-caption font-medium text-faint">{eyebrow}</div>
            <div className="truncate text-heading font-semibold tracking-[-0.01em]">{title}</div>
          </div>
        </div>
        {slot !== "left" && slot !== "thumb-wheel" && (
          <div className="mt-3 flex min-h-7 items-center justify-between gap-2">
            <span className="inline-flex h-6 min-w-0 items-center gap-1.5 rounded-full bg-ink/5.5 px-2.5 text-caption font-medium text-sub">
              <span className={cn("size-1.5 flex-none rounded-full", changed ? "bg-acc" : "bg-ink/30")} />
              <span className="truncate">{scopeText(settings, profile, editing, key)}</span>
            </span>
            {changed && (
              <button
                type="button"
                disabled={busy}
                onClick={() => void run(null)}
                title={`Go back to ${label(settings, back)}`}
                className="inline-flex h-7 flex-none items-center gap-1.5 rounded-lg px-2 text-small text-sub transition-colors hover:bg-ink/5 hover:text-ink"
              >
                <Icon name="reset" className="size-3.5" />
                {profile === ALL_APPS ? "Use default" : `Use ${profileName(settings, settings.config.profiles[profile]?.parent ?? ALL_APPS)}`}
              </button>
            )}
          </div>
        )}
      </div>

      {gestures && (
        <div className="flex-none border-t border-line/6 px-4 pt-3 pb-3">
          <div className="mb-2 flex items-center justify-between gap-2">
            <span className="text-caption font-medium text-faint">Hold the button and swipe</span>
            <button
              type="button"
              onClick={() => setTarget(target === "button" ? "direction" : "button")}
              className="rounded-md px-1.5 py-0.5 text-caption font-medium text-sub transition-colors hover:bg-ink/5 hover:text-ink"
            >
              {target === "button" ? "Change a swipe" : "Use it for one action"}
            </button>
          </div>
          <GesturePad
            settings={settings}
            profile={profile}
            value={direction}
            onChange={(d) => {
              setDirection(d);
              setTarget("direction");
            }}
          />
        </div>
      )}

      {error && (
        <p role="alert" className="mx-4 mb-2 flex-none rounded-lg bg-acc/8 px-3 py-2 text-small text-acc-ink">
          {error}
        </p>
      )}

      {slot === "left" ? (
        <div className="px-4 pb-4">
          <Note>Left click always stays a left click, so the mouse can never lock you out. Every other control is yours to change.</Note>
        </div>
      ) : slot === "thumb-wheel" ? (
        <div className="flex flex-col gap-3 px-4 pb-4">
          <Note>
            The thumb wheel scrolls sideways. Its speed and direction are with the scroll wheel settings.
          </Note>
          <button
            type="button"
            onClick={() => onNavigate("scroll")}
            className="inline-flex h-8 w-fit items-center gap-1 rounded-lg px-2.5 text-small font-medium shadow-btn-ghost transition-shadow hover:shadow-btn-ghost-hover"
          >
            Open Point and scroll
            <Icon name="chev" className="size-3.5" />
          </button>
        </div>
      ) : (
        <div className="min-h-0 flex-1 overflow-y-auto border-t border-line/6 px-2 pt-3 pb-2">
          <ActionPicker
            key={`${profile}:${slot}:${editing}:${key}`}
            settings={settings}
            value={value}
            exclude={editing === "gestures" ? ["gestures", "ring"] : []}
            busy={busy}
            onPick={(b) => void run(b)}
          />
        </div>
      )}
    </aside>
  );
}

/** Pick a control on the drawing, then choose what it does. */
export function Buttons({
  device,
  settings,
  onEdit,
  onNavigate,
}: {
  device: Device;
  settings: Settings | null;
  onEdit: (e: Edit) => Promise<void>;
  onNavigate: (id: ScreenId) => void;
}) {
  const model = modelFor(device);
  const [selected, setSelected] = useState<Slot>(model.controls[0]?.slot ?? "left");
  const [profile, setProfile] = useState<string>(ALL_APPS);
  const inspector = useRef<HTMLDivElement>(null);
  // In the stacked (narrow) layout the inspector sits under the mouse, so
  // bring its top into view when a control is picked. In the wide layout it is
  // always visible and this does nothing.
  const pick = (slot: Slot) => {
    setSelected(slot);
    requestAnimationFrame(() => {
      const el = inspector.current;
      if (!el) return;
      const top = el.getBoundingClientRect().top;
      if (top > window.innerHeight - 160) el.scrollIntoView({ block: "start", behavior: "smooth" });
    });
  };
  const lit = usePress(device.id, (slot) => {
    if (model.controls.some((c) => c.slot === slot)) pick(slot);
  });

  if (!settings) {
    return (
      <div className="px-4 pt-1 pb-6">
        <Note icon="warn">HeyMouse isn't running, so its settings can't be shown. Start it, and this screen fills in.</Note>
      </div>
    );
  }
  const current = settings.config.profiles[profile] ? profile : ALL_APPS;

  return (
    <div className="@container h-full">
      <div className="flex flex-col gap-3 px-4 pt-1 pb-4 @min-[54rem]:h-full">
        <div className="flex flex-none items-center justify-between gap-3">
          <ProfileChips settings={settings} value={current} onChange={setProfile} />
        </div>
        <div className="grid grid-cols-1 gap-4 @min-[54rem]:min-h-0 @min-[54rem]:flex-1 @min-[54rem]:grid-cols-[minmax(0,1fr)_320px]">
          <div className="flex min-w-0 flex-col items-center justify-center gap-3 rounded-xl">
            <div className="w-full max-w-[680px]">
              <Stage model={model} settings={settings} profile={current} selected={selected} lit={lit} onSelect={pick} />
            </div>
            <div className="flex flex-wrap items-center justify-center gap-x-4 gap-y-2 text-meta text-sub">
              <span className="inline-flex items-center gap-1.5">
                <span className="size-1.5 rounded-full bg-acc" />
                {current === ALL_APPS ? "Changed from how HeyMouse comes" : `Changed for ${profileName(settings, current)}`}
              </span>
              <span className="inline-flex items-center gap-1.5">
                <Icon name="info" className="size-3.5" />
                Press a button on your mouse to jump to it
              </span>
            </div>
          </div>
          <div ref={inspector} className="flex min-w-0 scroll-mt-2 flex-col @min-[54rem]:min-h-0">
            <Inspector
              model={model}
              settings={settings}
              profile={current}
              slot={selected}
              onEdit={onEdit}
              onNavigate={onNavigate}
            />
          </div>
        </div>
      </div>
    </div>
  );
}
