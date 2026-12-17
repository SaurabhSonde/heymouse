// The Action ring screen: the ring as it opens on screen, with its eight
// slots. Pick a slot, then choose what it runs. Each app profile can have
// its own ring; slots it doesn't change come from the profile it falls back
// to.
import { useEffect, useState } from "react";
import { ActionPicker } from "@/components/action-picker";
import { Icon } from "@/components/icon";
import { ProfileChips } from "@/components/profile-chips";
import { ErrorLine, PanelHead, ScopeRow, SidePanel, useEditRunner } from "@/components/side-panel";
import { Toggle } from "@/components/toggle";
import { modelFor, SLOT_NAMES } from "@/components/mouse/models";
import type { Slot } from "@/components/mouse/draw";
import type { Device, Edit, Settings } from "@/lib/backend";
import { ALL_APPS, fallback, isChanged, label, profileName, resolve } from "@/lib/bindings";
import type { Focus, Navigate } from "@/lib/screens";
import { useWidth } from "@/lib/use-width";
import { cn } from "@/lib/utils";

/** The eight slots, clockwise from the top, as the settings file names them. */
export const RING_SLOTS = ["up", "up-right", "right", "down-right", "down", "down-left", "left", "up-left"] as const;
type RingSlot = (typeof RING_SLOTS)[number];
export const RING_NAMES: Record<RingSlot, string> = {
  up: "Up",
  "up-right": "Up right",
  right: "Right",
  "down-right": "Down right",
  down: "Down",
  "down-left": "Down left",
  left: "Left",
  "up-left": "Up left",
};

/** What a ring slot can't run: only plain actions open from the ring. */
const NOT_IN_RING = ["ring", "gestures", "hscroll", "zoom", "scroll-mode", "dpi-cycle"];

// The ring is drawn in a 460 unit box, as in the app design and the ring
// GNOME shows, and is 420 pixels across at full size.
const BOX = 460;
const FULL = 420;
const C = BOX / 2;
const SLOT_R = 176;

const rad = (deg: number) => (deg * Math.PI) / 180;
const at = (r: number, deg: number) => `${(C + r * Math.cos(rad(deg))).toFixed(2)} ${(C + r * Math.sin(rad(deg))).toFixed(2)}`;
const angle = (i: number) => -90 + i * 45;

function sector(i: number) {
  const r1 = 72;
  const r2 = 218;
  const a0 = angle(i) - 22.5;
  const a1 = angle(i) + 22.5;
  return `M${at(r1, a0)}L${at(r2, a0)}A${r2} ${r2} 0 0 1 ${at(r2, a1)}L${at(r1, a1)}A${r1} ${r1} 0 0 0 ${at(r1, a0)}Z`;
}

// Arrow keys move to the slot that lies that way on screen, so Left from
// Down lands on Down left, not on the slot before it in the list.
const neighbour = (i: number, dx: number, dy: number) => {
  const p = (j: number) => [Math.cos(rad(angle(j))), Math.sin(rad(angle(j)))];
  const [x0, y0] = p(i);
  let best = i;
  let score = Infinity;
  for (let j = 0; j < 8; j++) {
    if (j === i) continue;
    const [x, y] = p(j);
    const along = (x - x0) * dx + (y - y0) * dy;
    if (along < 0.05) continue;
    const across = Math.abs((x - x0) * dy - (y - y0) * dx);
    const s = along + across * 2;
    if (s < score) [best, score] = [j, s];
  }
  return best;
};

const SPOKES = RING_SLOTS.map((_, i) => `M${at(76, angle(i) + 22.5)}L${at(214, angle(i) + 22.5)}`).join("");

/** An empty slot shows nothing when the ring opens. */
function slotText(settings: Settings, binding: string | null): string | null {
  return binding === null || binding === "none" ? null : label(settings, binding);
}

function RingPicture({
  settings,
  profile,
  selected,
  onSelect,
}: {
  settings: Settings;
  profile: string;
  selected: number;
  onSelect: (i: number) => void;
}) {
  const { ref, width } = useWidth();
  const size = Math.min(FULL, width || FULL);
  const k = size / FULL;

  const move = (e: React.KeyboardEvent, i: number) => {
    const dir = ({ ArrowRight: [1, 0], ArrowLeft: [-1, 0], ArrowDown: [0, 1], ArrowUp: [0, -1] } as const)[
      e.key as "ArrowRight"
    ];
    if (!dir) return;
    e.preventDefault();
    const next = neighbour(i, dir[0], dir[1]);
    if (next === i) return;
    onSelect(next);
    (e.currentTarget.parentElement?.querySelector(`[data-slot-index="${next}"]`) as HTMLElement | null)?.focus();
  };

  return (
    <div ref={ref} className="flex w-full justify-center">
      <div style={{ width: size, height: size }} className="relative flex-none">
        <div
          role="radiogroup"
          aria-label="Ring slots"
          style={{ width: FULL, height: FULL, transform: `scale(${k})` }}
          className="absolute top-0 left-0 origin-top-left"
        >
          <svg viewBox={`0 0 ${BOX} ${BOX}`} aria-hidden="true" className="absolute inset-0 size-full overflow-visible text-ink">
            <circle cx={C} cy={C} r="226" fill="currentColor" fillOpacity=".025" stroke="currentColor" strokeOpacity=".08" />
            <path
              d={sector(selected)}
              className="fill-acc/9 stroke-acc/40"
              strokeWidth="1"
            />
            <path d={SPOKES} stroke="currentColor" strokeOpacity=".07" strokeWidth="1" />
            <circle cx={C} cy={C} r="72" fill="none" stroke="currentColor" strokeOpacity=".08" strokeDasharray="2 4" />
          </svg>

          <div className="absolute top-1/2 left-1/2 z-[1] -mt-16 -ml-16 flex size-32 flex-col items-center justify-center gap-1 rounded-full bg-card px-3 text-center shadow-[0_0_0_1px_rgb(var(--line)/0.08),0_10px_30px_-14px_rgb(var(--shadow-rgb)/0.3)]">
            <span className="text-caption font-medium text-faint">Ring for</span>
            <b className="max-w-full truncate text-label font-semibold">{profileName(settings, profile)}</b>
            <span className="text-micro text-faint">Flick, then let go</span>
          </div>

          {RING_SLOTS.map((slot, i) => {
            const x = ((C + SLOT_R * Math.cos(rad(angle(i)))) / BOX) * 100;
            const y = ((C + SLOT_R * Math.sin(rad(angle(i)))) / BOX) * 100;
            const b = resolve(settings.config, profile, "ring", slot).binding;
            const text = slotText(settings, b);
            const on = i === selected;
            const changed = isChanged(settings, profile, "ring", slot);
            return (
              <button
                key={slot}
                type="button"
                role="radio"
                aria-checked={on}
                tabIndex={on ? 0 : -1}
                data-slot-index={i}
                aria-label={`${RING_NAMES[slot]}: ${text ?? "empty"}`}
                onClick={() => onSelect(i)}
                onKeyDown={(e) => move(e, i)}
                style={{ left: `${x}%`, top: `${y}%` }}
                className={cn(
                  "absolute z-[2] -mt-5 -ml-[70px] flex h-10 w-[140px] flex-col items-center justify-center gap-0.5 rounded-xl bg-card px-2.5 text-center leading-[1.2] transition-[transform,box-shadow] duration-200 ease-out-expo hover:-translate-y-px",
                  on
                    ? "shadow-[0_0_0_1.5px_rgb(var(--ink)),0_0_0_6px_rgb(var(--acc)/0.18),0_8px_18px_-8px_rgb(var(--shadow-rgb)/0.35)]"
                    : "shadow-[0_0_0_1px_rgb(var(--line)/0.08),0_2px_8px_-4px_rgb(var(--shadow-rgb)/0.16)]",
                )}
              >
                <small className={cn("text-micro font-medium", changed ? "text-acc-ink" : "text-faint")}>
                  {RING_NAMES[slot]}
                </small>
                <span className={cn("max-w-full truncate text-meta font-medium", !text && "text-faint")}>
                  {text ?? "Empty"}
                </span>
              </button>
            );
          })}
        </div>
      </div>
    </div>
  );
}

/** The buttons that open the ring in this profile, by name. */
function openers(settings: Settings, profile: string, slots: Slot[]): Slot[] {
  return slots.filter((s) => resolve(settings.config, profile, "buttons", s).binding === "ring");
}

function Cell({ title, children, className }: { title: string; children: React.ReactNode; className?: string }) {
  return (
    <div className={cn("flex min-w-0 flex-col gap-2 px-5 py-4", className)}>
      <div className="text-caption font-medium text-faint">{title}</div>
      {children}
    </div>
  );
}

function RingSettings({
  device,
  settings,
  profile,
  busy,
  onSetting,
  onNavigate,
}: {
  device: Device;
  settings: Settings;
  profile: string;
  busy: boolean;
  onSetting: (path: string, value: boolean) => void;
  onNavigate: Navigate;
}) {
  const model = modelFor(device);
  const names = openers(
    settings,
    profile,
    model.controls.map((c) => c.slot),
  );
  const haptic = model.controls.some((c) => c.slot === "haptic-panel");
  const tick = settings.config.haptics.events.ring.on;
  return (
    <div className="grid w-full max-w-[600px] grid-cols-1 overflow-hidden rounded-xl bg-card shadow-card @min-[34rem]:grid-cols-2">
      <Cell title="Opens with">
        <div className="flex min-h-8 items-center justify-between gap-2">
          <span className={cn("truncate text-body font-medium", names.length === 0 && "text-sub")}>
            {names.length ? names.map((s) => SLOT_NAMES[s]).join(", ") : "No button yet"}
          </span>
          <button
            type="button"
            onClick={() => onNavigate("buttons", { control: names[0], profile })}
            className="inline-flex h-7 flex-none items-center gap-0.5 rounded-lg px-2 text-small font-medium text-sub transition-colors hover:bg-ink/5 hover:text-ink"
          >
            {names.length ? "Change" : "Choose one"}
            <Icon name="chev" className="size-3.5" />
          </button>
        </div>
      </Cell>
      {haptic ? (
        <Cell title="Tick as you move" className="border-t border-line/6 @min-[34rem]:border-t-0 @min-[34rem]:border-l">
          <div className="flex min-h-8 items-center justify-between gap-2">
            <span className="text-small text-sub">A light tap on each slot</span>
            <Toggle
              label="Tick as you move"
              checked={tick}
              disabled={busy}
              onChange={(on) => onSetting("haptics.events.ring.on", on)}
            />
          </div>
        </Cell>
      ) : (
        <Cell title="Picking" className="border-t border-line/6 @min-[34rem]:border-t-0 @min-[34rem]:border-l">
          <div className="flex min-h-8 items-center text-small text-sub">Hold and flick, or tap and click a slot</div>
        </Cell>
      )}
    </div>
  );
}

/** Pick a ring slot, then choose what it runs. */
export function Ring({
  device,
  settings,
  onEdit,
  focus = {},
  onNavigate,
}: {
  device: Device;
  settings: Settings | null;
  onEdit: (e: Edit) => Promise<void>;
  focus?: Focus;
  onNavigate: Navigate;
}) {
  const [selected, setSelected] = useState(0);
  const [profile, setProfile] = useState<string>(() =>
    focus.profile && settings?.config.profiles[focus.profile] ? focus.profile : ALL_APPS,
  );
  const { busy, error, setError, run } = useEditRunner(onEdit);

  useEffect(() => setError(null), [selected, profile, setError]);

  if (!settings) {
    return (
      <div className="px-4 pt-1 pb-6">
        <p className="text-small text-sub">HeyMouse isn't running, so the ring can't be shown. Start it, and this screen fills in.</p>
      </div>
    );
  }
  const current = settings.config.profiles[profile] ? profile : ALL_APPS;
  const slot = RING_SLOTS[selected];
  const value = resolve(settings.config, current, "ring", slot).binding;
  const back = fallback(settings, current, "ring", slot);
  const setSlot = (binding: string | null) => void run({ kind: "ring", profile: current, slot, binding });

  return (
    <div className="@container h-full">
      <div className="flex flex-col gap-3 px-4 pt-1 pb-4 @min-[54rem]:h-full">
        <div className="flex flex-none items-center justify-between gap-3">
          <ProfileChips settings={settings} value={current} onChange={setProfile} />
        </div>
        <div className="grid grid-cols-1 gap-4 @min-[54rem]:min-h-0 @min-[54rem]:flex-1 @min-[54rem]:grid-cols-[minmax(0,1fr)_320px]">
          <div className="flex min-w-0 flex-col items-center justify-center gap-5 py-2">
            <RingPicture settings={settings} profile={current} selected={selected} onSelect={setSelected} />
            <RingSettings
              device={device}
              settings={settings}
              profile={current}
              busy={busy}
              onSetting={(path, v) => void run({ kind: "setting", path, value: v })}
              onNavigate={onNavigate}
            />
          </div>
          <div className="flex min-w-0 flex-col @min-[54rem]:min-h-0">
            <SidePanel label="What the ring slot runs">
              <PanelHead
                badge={selected + 1}
                eyebrow={`Ring slot · ${RING_NAMES[slot]}`}
                title={slotText(settings, value) ?? "Empty"}
                scope={
                  <ScopeRow
                    settings={settings}
                    profile={current}
                    kind="ring"
                    slot={slot}
                    back={back}
                    busy={busy}
                    onReset={() => setSlot(null)}
                  />
                }
              />
              <ErrorLine error={error} />
              <div className="min-h-0 flex-1 overflow-y-auto border-t border-line/6 px-2 pt-3 pb-2">
                <ActionPicker
                  key={`${current}:${slot}`}
                  settings={settings}
                  value={value}
                  exclude={NOT_IN_RING}
                  busy={busy}
                  onPick={(b) => setSlot(b)}
                />
              </div>
            </SidePanel>
          </div>
        </div>
      </div>
    </div>
  );
}
