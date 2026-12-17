import { useState } from "react";
import { Icon } from "@/components/icon";
import { modelFor } from "@/components/mouse/models";
import { Range } from "@/components/range";
import { Segmented } from "@/components/segmented";
import { ErrorLine, useEditRunner } from "@/components/side-panel";
import { Toggle } from "@/components/toggle";
import type { Config, Device, Edit, Settings } from "@/lib/backend";
import { ALL_APPS, label as bindingLabel, resolve } from "@/lib/bindings";
import type { Navigate } from "@/lib/screens";
import { cn } from "@/lib/utils";

const DPI_MIN = 400;
const DPI_MAX = 8000;
const DPI_PRESETS = [800, 1200, 1600, 3200, 4000];

type Mode = Config["scroll"]["mode"];
const MODES: { value: Mode; label: string }[] = [
  { value: "smartshift", label: "SmartShift" },
  { value: "ratchet", label: "Ratchet" },
  { value: "free", label: "Free spin" },
];
const MODE_TEXT: Record<Mode, string> = {
  smartshift: "Clicks line by line, and spins freely when you flick it.",
  ratchet: "Always clicks line by line, for precise scrolling.",
  free: "Always spins freely, for long pages and documents.",
};

const fmt = (n: number) => n.toLocaleString("en-US");

function Card({
  title,
  aside,
  children,
  className,
}: {
  title: string;
  aside?: React.ReactNode;
  children: React.ReactNode;
  className?: string;
}) {
  return (
    <section aria-label={title} className={cn("rounded-xl bg-card shadow-card", className)}>
      <div className="flex min-h-8 items-center justify-between gap-3 px-5 pt-4 pb-1">
        <h2 className="text-ui font-semibold tracking-[-0.005em]">{title}</h2>
        {aside}
      </div>
      <div className="px-5 pb-2">{children}</div>
    </section>
  );
}

function Row({
  title,
  detail,
  children,
  first,
}: {
  title: string;
  detail?: string;
  children: React.ReactNode;
  first?: boolean;
}) {
  return (
    <div className={cn("flex min-h-14 items-center justify-between gap-4 py-3", !first && "border-t border-line/6")}>
      <div className="min-w-0">
        <div className="text-label font-medium">{title}</div>
        {detail && <div className="mt-0.5 text-meta text-sub">{detail}</div>}
      </div>
      <div className="flex flex-none items-center">{children}</div>
    </div>
  );
}

/** A small slider with its number beside it, for a row. */
function RowRange({
  value,
  min,
  max,
  label,
  onCommit,
}: {
  value: number;
  min: number;
  max: number;
  label: string;
  onCommit: (v: number) => void;
}) {
  const [live, setLive] = useState<number | null>(null);
  return (
    <div className="flex w-[200px] items-center gap-3">
      <div className="flex-1">
        <Range
          value={value}
          min={min}
          max={max}
          label={label}
          onLive={setLive}
          onCommit={(v) => {
            setLive(null);
            onCommit(v);
          }}
        />
      </div>
      <span className="inline-flex h-6 min-w-9 items-center justify-center rounded-md bg-ink/5 px-1.5 font-mono text-caption text-ink tabular-nums">
        {live ?? value}
      </span>
    </div>
  );
}

/** Rows of grey lines to scroll through, to feel the wheel settings. */
function TryPad() {
  return (
    <div
      tabIndex={0}
      aria-label="Scroll test area"
      className="h-[140px] overflow-y-auto rounded-xl bg-ink/[0.035] p-3 outline-none focus-visible:shadow-[0_0_0_2px_rgb(var(--acc)/0.6)]"
    >
      {Array.from({ length: 48 }, (_, i) => (
        <div key={i} className="flex h-6 items-center gap-3">
          <span className="w-5 font-mono text-micro text-faint tabular-nums">{String(i + 1).padStart(2, "0")}</span>
          <i className="block h-1.5 rounded-[3px] bg-ink/12" style={{ width: `${30 + (((i + 1) * 37) % 60)}%` }} />
        </div>
      ))}
    </div>
  );
}

/** Pointer speed, the scroll wheel and the thumb wheel. These apply to every app. */
export function Scroll({
  device,
  settings,
  onEdit,
  onNavigate,
}: {
  device: Device;
  settings: Settings | null;
  onEdit: (e: Edit) => Promise<void>;
  onNavigate: Navigate;
}) {
  const { busy, error, run } = useEditRunner(onEdit);
  const [dpiLive, setDpiLive] = useState<number | null>(null);

  if (!settings) {
    return (
      <div className="px-4 pt-1 pb-6">
        <p className="text-small text-sub">
          HeyMouse isn't running, so these settings can't be shown. Start it, and this screen fills in.
        </p>
      </div>
    );
  }

  const { pointer, scroll, thumb_wheel } = settings.config;
  const set = (path: string, value: string | number | boolean) => void run({ kind: "setting", path, value });
  const model = modelFor(device);
  const hasThumb = model.controls.some((c) => c.slot === "thumb-wheel");
  const thumbAction = bindingLabel(settings, resolve(settings.config, ALL_APPS, "buttons", "thumb-wheel").binding);

  const dpi = dpiLive ?? pointer.dpi;
  const travel = ((1920 / Math.max(dpi, 1)) * 2.54).toFixed(1);

  const pointerCard = (
    <Card title="Pointer speed">
      <div className="mt-2 flex items-baseline gap-1">
        <span className="text-[40px] leading-none font-semibold tracking-[-0.03em] tabular-nums">{fmt(dpi)}</span>
        <span className="ml-1 text-body font-medium text-sub">DPI</span>
      </div>
      <p className="mt-2 text-small text-sub">About {travel} cm of hand movement crosses a 1920-pixel screen.</p>
      <div className="mt-4">
        <Range
          value={Math.min(DPI_MAX, Math.max(DPI_MIN, pointer.dpi))}
          min={DPI_MIN}
          max={DPI_MAX}
          step={50}
          label="Pointer speed in DPI"
          onLive={setDpiLive}
          onCommit={(v) => {
            setDpiLive(null);
            set("pointer.dpi", v);
          }}
        />
        <div className="mt-1 flex justify-between font-mono text-micro text-faint">
          <span>{fmt(DPI_MIN)}</span>
          <span>{fmt(DPI_MAX)}</span>
        </div>
      </div>
      <div className="mt-4 mb-3">
        <Segmented
          full
          label="Speed presets"
          options={DPI_PRESETS.map((v) => ({ value: v, label: fmt(v) }))}
          value={DPI_PRESETS.includes(dpi) ? dpi : -1}
          onChange={(v) => set("pointer.dpi", v)}
        />
      </div>
    </Card>
  );

  const thumbCard = hasThumb && (
    <Card
      title="Thumb wheel"
      aside={
        <button
          type="button"
          onClick={() => onNavigate("buttons", { control: "thumb-wheel", profile: ALL_APPS })}
          className="inline-flex h-7 items-center gap-0.5 rounded-lg px-2 text-small font-medium text-sub transition-colors hover:bg-ink/5 hover:text-ink"
        >
          {thumbAction}
          <Icon name="chev" className="size-3.5" />
        </button>
      }
    >
      <Row first title="Invert direction" detail="Rolling forward moves the other way">
        <Toggle
          label="Invert thumb wheel"
          checked={thumb_wheel.inverted}
          onChange={(on) => set("thumb_wheel.inverted", on)}
        />
      </Row>
    </Card>
  );

  const wheelCard = (
    <Card title="Scroll wheel">
      <div className="mt-2">
        <Segmented full label="Scroll mode" options={MODES} value={scroll.mode} onChange={(m) => set("scroll.mode", m)} />
      </div>
      <p className="mt-3 mb-1 text-small text-sub">{MODE_TEXT[scroll.mode]}</p>
      {scroll.mode === "smartshift" && (
        <Row first title="Flick needed to spin free" detail="Lower needs a lighter flick">
          <RowRange
            value={scroll.smartshift_threshold}
            min={1}
            max={50}
            label="SmartShift sensitivity"
            onCommit={(v) => set("scroll.smartshift_threshold", v)}
          />
        </Row>
      )}
      <Row first={scroll.mode !== "smartshift"} title="Natural direction" detail="Content follows your finger, like a touchpad">
        <Toggle label="Natural scroll direction" checked={scroll.natural} onChange={(on) => set("scroll.natural", on)} />
      </Row>
    </Card>
  );

  const tryCard = (
    <Card title="Try it here" aside={<span className="text-meta text-faint">Scroll inside the box</span>}>
      <div className="pt-3 pb-3">
        <TryPad />
      </div>
    </Card>
  );

  return (
    <div className="@container">
      <div className="flex flex-col gap-3 px-4 pt-1 pb-4">
        <ErrorLine error={error} />
        <div
          aria-busy={busy}
          className="grid grid-cols-1 items-start gap-4 @min-[54rem]:grid-cols-2"
        >
          <div className="flex min-w-0 flex-col gap-4">
            {pointerCard}
            {thumbCard}
          </div>
          <div className="flex min-w-0 flex-col gap-4">
            {wheelCard}
            {tryCard}
          </div>
        </div>
      </div>
    </div>
  );
}
