import { useEffect, useRef, useState } from "react";
import { Battery } from "@/components/battery";
import { Icon, type IconName } from "@/components/icon";
import { LiveDot } from "@/components/live-dot";
import { MousePicture } from "@/components/mouse-picture";
import type { Slot } from "@/components/mouse/draw";
import { CONTROL_SLOTS, LIGHT_ONLY, SLOT_NAMES, aspect, modelFor, place, type Model } from "@/components/mouse/models";
import { Card } from "@/components/ui/card";
import { backend, type Device, type Summary } from "@/lib/backend";
import type { ScreenId } from "@/lib/screens";
import { cn } from "@/lib/utils";

const SCROLL_NAMES: Record<Summary["scrollMode"], string> = {
  smartshift: "SmartShift",
  ratchet: "Ratchet",
  free: "Free spin",
};

const HAPTIC_NAMES: Record<Summary["haptics"], string> = {
  off: "Off",
  subtle: "Subtle",
  medium: "Medium",
  strong: "Strong",
};

/** How long a quick press stays lit, so a tap is still seen. */
const MIN_LIT_MS = 450;

/**
 * The control being held now, and the last one pressed, from the service's
 * ButtonPressed signal for this mouse.
 */
function usePresses(device: string) {
  const [lit, setLit] = useState<Slot | null>(null);
  const [last, setLast] = useState<Slot | null>(null);
  const since = useRef(0);
  const timer = useRef<ReturnType<typeof setTimeout>>(undefined);

  useEffect(() => {
    const stop = backend.onButton((e) => {
      if (e.device !== device) return;
      const slot = CONTROL_SLOTS[e.control];
      if (!slot) return;
      clearTimeout(timer.current);
      if (e.pressed) {
        since.current = Date.now();
        setLit(slot);
        if (!LIGHT_ONLY.has(e.control)) setLast(slot);
      } else {
        const left = MIN_LIT_MS - (Date.now() - since.current);
        timer.current = setTimeout(() => setLit((s) => (s === slot ? null : s)), Math.max(0, left));
      }
    });
    return () => {
      stop();
      clearTimeout(timer.current);
    };
  }, [device]);

  return { lit, last };
}

function Picture({
  model,
  lit,
  onPick,
}: {
  model: Model;
  lit: Slot | null;
  onPick: () => void;
}) {
  return (
    <div className="relative w-full max-w-72" style={{ aspectRatio: aspect(model) }}>
      <MousePicture model={model} lit={lit} className="absolute inset-0" />
      {model.controls.map((c, i) => (
        <button
          key={c.slot}
          type="button"
          onClick={onPick}
          aria-label={`${i + 1}, ${SLOT_NAMES[c.slot]}. Change what it does`}
          style={place(model, c)}
          className={cn(
            "absolute z-[1] flex size-6 -translate-1/2 items-center justify-center rounded-full font-mono text-[11px] font-semibold tabular-nums",
            "transition-[transform,background-color,color,box-shadow] duration-200 ease-out-expo hover:scale-110",
            lit === c.slot
              ? "bg-acc text-white shadow-[0_0_0_1px_rgb(var(--acc)),0_0_0_7px_rgb(var(--acc)/0.2)]"
              : "bg-card text-ink shadow-[0_0_0_1px_rgb(var(--ink)/0.2),0_2px_6px_rgb(var(--shadow-rgb)/0.16)]",
          )}
        >
          {i + 1}
        </button>
      ))}
    </div>
  );
}

function connectionIcon(connection: string): IconName {
  return /bluetooth/i.test(connection) ? "bt" : "bolt";
}

function MouseCard({
  device,
  model,
  summary,
  onPick,
}: {
  device: Device;
  model: Model;
  summary: Summary | null;
  onPick: () => void;
}) {
  const { lit, last } = usePresses(device.id);
  const action = last && summary?.buttons.find((b) => b.slot === last)?.action;

  return (
    <Card className="items-center gap-0 px-5 pt-6 pb-6">
      <Picture model={model} lit={lit} onPick={onPick} />
      {model.key === "generic" && (
        <p className="mt-4 max-w-72 text-center text-meta text-faint">
          HeyMouse has no drawing of the {device.name} yet, so this shows only the controls every mouse has.
        </p>
      )}

      <div className="mt-6 inline-flex h-9 items-center gap-3 rounded-full bg-card pr-4 pl-3 text-body font-medium shadow-[0_0_0_1px_rgb(var(--line)/0.08),0_2px_8px_-4px_rgb(var(--shadow-rgb)/0.16)]">
        {device.battery !== null && (
          <>
            <span className="flex items-center gap-2">
              <Battery percent={device.battery} />
              <span className="tabular-nums">{device.battery}%</span>
            </span>
            <span className="h-3.5 w-px bg-line/12" aria-hidden="true" />
          </>
        )}
        <span className="flex items-center gap-1.5 text-sub">
          <Icon name={connectionIcon(device.connection)} className="size-3.5" />
          {device.connection}
        </span>
      </div>

      <p className="mt-3 min-h-5 max-w-full text-center text-small text-balance text-sub" aria-live="polite">
        <LiveDot className="mr-2 inline-block align-[1px]" />
        {last ? (
          <span>
            You pressed <b className="font-medium whitespace-nowrap text-ink">{SLOT_NAMES[last]}</b>
            {action ? (
              <>
                , set to <b className="font-medium whitespace-nowrap text-ink">{action}</b>
              </>
            ) : (
              <>, which isn't set to anything yet</>
            )}
          </span>
        ) : (
          <span>Press a button on your mouse to see what it does</span>
        )}
      </p>
    </Card>
  );
}

function BatteryCard({ device }: { device: Device }) {
  const pct = device.battery;
  const filled = pct === null ? 0 : Math.round(pct / 10);
  return (
    <Card className="gap-0 p-5">
      <div className="flex items-center justify-between gap-3">
        <h2 className="text-title font-semibold">Battery</h2>
        {pct !== null && pct <= 15 && (
          <span className="inline-flex h-6 items-center gap-1.5 rounded-full bg-acc/12 px-2.5 text-caption font-medium text-acc-ink">
            <span className="size-1.5 rounded-full bg-acc" />
            Charge soon
          </span>
        )}
      </div>
      {pct === null ? (
        <p className="mt-3 text-small text-sub">Your mouse hasn't said how full its battery is yet.</p>
      ) : (
        <>
          <div className="mt-4 flex items-baseline gap-1">
            <span className="text-[40px] leading-none font-semibold tracking-[-0.03em] tabular-nums">{pct}</span>
            <span className="text-body font-medium text-sub">%</span>
          </div>
          <div className="mt-3 flex gap-1" aria-hidden="true">
            {Array.from({ length: 10 }, (_, i) => (
              <i
                key={i}
                className={cn("h-2 flex-1 rounded-full", i < filled ? (pct <= 15 ? "bg-acc" : "bg-ink") : "bg-ink/8")}
              />
            ))}
          </div>
          <p className="mt-3 text-meta text-faint">Reported by the mouse over {device.connection}</p>
        </>
      )}
    </Card>
  );
}

function Stat({ label, value }: { label: string; value: string }) {
  return (
    <div className="rounded-xl bg-card px-4 py-3.5 shadow-card">
      <div className="text-meta font-medium text-faint">{label}</div>
      <div className="mt-1 truncate text-heading font-semibold tracking-[-0.01em]">{value}</div>
    </div>
  );
}

function QuickLink({ icon, title, detail, onClick }: { icon: IconName; title: string; detail: string; onClick: () => void }) {
  return (
    <button
      type="button"
      onClick={onClick}
      className="group flex min-h-16 w-full items-center gap-3 rounded-xl p-3 text-left transition-colors duration-150 hover:bg-ink/4"
    >
      <span className="flex size-10 flex-none items-center justify-center rounded-xl bg-ink/5 text-sub">
        <Icon name={icon} />
      </span>
      <span className="min-w-0 flex-1">
        <span className="block text-body font-medium">{title}</span>
        <span className="mt-0.5 block truncate text-meta text-sub">{detail}</span>
      </span>
      <Icon
        name="chev"
        className="size-4 flex-none text-faint transition-[transform,color] duration-150 group-hover:translate-x-0.5 group-hover:text-ink"
      />
    </button>
  );
}

function plural(n: number, one: string, many = `${one}s`): string {
  return `${n} ${n === 1 ? one : many}`;
}

function appsDetail(summary: Summary | null): string {
  if (!summary || summary.appProfiles === 0) return "No app profiles yet";
  const names = summary.appNames;
  if (names.length <= 2) return names.join(" and ");
  return `${names.slice(0, 2).join(", ")} and ${names.length - 2} more`;
}

/** Everything about the connected mouse at a glance. */
export function Overview({
  device,
  summary,
  activeProfile,
  onNavigate,
}: {
  device: Device;
  summary: Summary | null;
  activeProfile: string;
  onNavigate: (id: ScreenId) => void;
}) {
  const model = modelFor(device);

  const unknown = "Not read yet";
  const buttonsDetail = [
    plural(model.controls.length, "control"),
    model.controls.some((c) => c.slot === "gesture") && summary ? plural(summary.gestures, "gesture direction") : null,
  ]
    .filter(Boolean)
    .join(", ");

  return (
    <div className="@container px-4 pt-1 pb-6">
      <div className="grid grid-cols-1 items-start gap-4 @min-[36rem]:grid-cols-[minmax(0,1fr)_minmax(0,340px)]">
        {/* The numbered controls take you to the Buttons screen. */}
        <MouseCard device={device} model={model} summary={summary} onPick={() => onNavigate("buttons")} />

        <div className="flex flex-col gap-3">
          <BatteryCard device={device} />

          <div className="grid grid-cols-2 gap-2">
            <Stat label="Pointer speed" value={summary ? `${summary.dpi.toLocaleString("en-US")} DPI` : unknown} />
            <Stat label="Scroll wheel" value={summary ? SCROLL_NAMES[summary.scrollMode] : unknown} />
            {model.haptic ? (
              <Stat label="Haptics" value={summary ? HAPTIC_NAMES[summary.haptics] : unknown} />
            ) : (
              <Stat label="Profile in use" value={activeProfile || "All apps"} />
            )}
            <Stat label="App profiles" value={summary ? String(summary.appProfiles) : unknown} />
          </div>

          <Card className="gap-0 p-1">
            <QuickLink
              icon="buttons"
              title="Change what each button does"
              detail={buttonsDetail}
              onClick={() => onNavigate("buttons")}
            />
            {model.haptic && (
              <QuickLink
                icon="ring"
                title="Set up the action ring"
                detail={summary ? `${plural(summary.ringSlots, "shortcut")} on the haptic panel` : "Shortcuts on the haptic panel"}
                onClick={() => onNavigate("ring")}
              />
            )}
            <QuickLink icon="apps" title="Make it different per app" detail={appsDetail(summary)} onClick={() => onNavigate("apps")} />
          </Card>
        </div>
      </div>
    </div>
  );
}
