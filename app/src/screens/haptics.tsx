import { useEffect, useRef, useState } from "react";
import { Icon } from "@/components/icon";
import { modelFor } from "@/components/mouse/models";
import { PatternSelect } from "@/components/pattern-select";
import { Card, Row } from "@/components/section";
import { Segmented } from "@/components/segmented";
import { ErrorLine, useEditRunner } from "@/components/side-panel";
import { Toggle } from "@/components/toggle";
import { Button } from "@/components/ui/button";
import { backend, type Device, type Edit, type HapticPattern, type Settings } from "@/lib/backend";
import { AMPLITUDE, EVENTS, PATTERNS, STRENGTHS, patternName, wave } from "@/lib/haptics";
import { cn } from "@/lib/utils";

/** The big wave at the top. It traces itself in orange each time a pattern plays. */
function Scope({ pattern, amp, playKey }: { pattern: HapticPattern; amp: number; playKey: number }) {
  // The trace runs once per play, then the wave settles back to ink.
  const [playing, setPlaying] = useState(false);
  useEffect(() => {
    if (!playKey) return;
    setPlaying(true);
    const t = window.setTimeout(() => setPlaying(false), 950);
    return () => window.clearTimeout(t);
  }, [playKey]);
  return (
    <div className="rounded-xl bg-ink/[0.035] px-3 py-2">
      <svg
        className={cn("hm-scope block h-[120px] w-full", playing && "play")}
        viewBox="0 0 640 120"
        preserveAspectRatio="none"
        aria-hidden="true"
      >
        <path d="M0 60H640" stroke="currentColor" strokeOpacity={0.1} strokeDasharray="3 5" fill="none" />
        <path
          key={playKey}
          className="wv"
          d={wave(pattern, amp, 640, 120, 320)}
          pathLength={1}
          vectorEffect="non-scaling-stroke"
        />
      </svg>
    </div>
  );
}

/** One tile per pattern: its wave, its name, and a press plays it. */
function PatternTile({ id, name, on, onPick }: { id: HapticPattern; name: string; on: boolean; onPick: () => void }) {
  return (
    <button
      type="button"
      aria-pressed={on}
      onClick={onPick}
      className={cn(
        "hm-pat flex min-w-0 flex-col gap-2 rounded-xl bg-card p-3 text-left transition-shadow duration-150",
        on
          ? "on shadow-[0_0_0_1.5px_rgb(var(--ink))]"
          : "shadow-[0_0_0_1px_rgb(var(--line)/0.08)] hover:shadow-[0_0_0_1px_rgb(var(--line)/0.16)]",
      )}
    >
      <svg viewBox="0 0 200 34" preserveAspectRatio="none" aria-hidden="true" className="block h-8 w-full">
        <path d={wave(id, 0.9, 200, 34, 160)} vectorEffect="non-scaling-stroke" />
      </svg>
      <span className="flex min-w-0 items-center justify-between gap-2 text-small font-medium">
        <span className="truncate">{name}</span>
        <Icon name="play" className="size-3.5 flex-none text-faint" />
      </span>
    </button>
  );
}

/** How strong the taps are, what they feel like, and when the mouse taps. */
export function Haptics({
  device,
  settings,
  onEdit,
}: {
  device: Device;
  settings: Settings | null;
  onEdit: (e: Edit) => Promise<void>;
}) {
  const { busy, error, run } = useEditRunner(onEdit);
  const [shown, setShown] = useState<HapticPattern>(settings?.config.haptics.events.ring.pattern ?? "tick");
  const [playKey, setPlayKey] = useState(0);
  const [played, setPlayed] = useState<string | null>(null);
  const [playError, setPlayError] = useState<string | null>(null);
  const timer = useRef<number | undefined>(undefined);
  useEffect(() => () => window.clearTimeout(timer.current), []);

  const model = modelFor(device);
  if (!model.haptic) {
    return (
      <div className="px-4 pt-1 pb-6">
        <div className="flex items-start gap-3 rounded-xl bg-card px-5 py-4 shadow-card">
          <Icon name="info" className="mt-0.5 size-[18px] flex-none text-sub" />
          <p className="text-small text-sub">
            Haptics need a mouse with a haptic panel, like the MX Master 4. Your {device.name} doesn't have one, so
            there's nothing to set here and the action ring opens without a tap.
          </p>
        </div>
      </div>
    );
  }

  if (!settings) {
    return (
      <div className="px-4 pt-1 pb-6">
        <p className="text-small text-sub">
          HeyMouse isn't running, so these settings can't be shown. Start it, and this screen fills in.
        </p>
      </div>
    );
  }

  const { strength, events } = settings.config.haptics;
  const amp = AMPLITUDE[strength];
  const set = (path: string, value: string | boolean) => void run({ kind: "setting", path, value });

  const play = async (p: HapticPattern) => {
    setShown(p);
    setPlayKey((k) => k + 1);
    if (!amp) return;
    setPlayError(null);
    try {
      await backend.playHaptic(p);
      setPlayed(`Played ${patternName(p)} on your mouse`);
      window.clearTimeout(timer.current);
      timer.current = window.setTimeout(() => setPlayed(null), 1800);
    } catch (e) {
      setPlayError(String(e));
    }
  };

  const strengthCard = (
    <Card
      title="Strength"
      aside={
        <Segmented label="Haptic strength" options={STRENGTHS} value={strength} onChange={(s) => set("haptics.strength", s)} />
      }
    >
      <div className="pt-3 pb-3">
        <Scope pattern={shown} amp={amp} playKey={playKey} />
        <div className="mt-4 flex items-center justify-between gap-3">
          <div className="min-w-0">
            <div className="text-label font-medium">{patternName(shown)}</div>
            <div className="mt-0.5 text-meta text-sub" aria-live="polite">
              {!amp ? "Haptics are off" : (played ?? "Pick a pattern below to feel it")}
            </div>
          </div>
          <Button className="flex-none" disabled={!amp} onClick={() => void play(shown)}>
            <Icon name="play" className="size-3.5" />
            Feel it on your mouse
          </Button>
        </div>
      </div>
    </Card>
  );

  const tiles = (
    <div role="group" aria-label="Tap patterns" className="grid grid-cols-2 gap-2 @min-[30rem]:grid-cols-3">
      {PATTERNS.map((p) => (
        <PatternTile key={p.id} id={p.id} name={p.name} on={shown === p.id} onPick={() => void play(p.id)} />
      ))}
    </div>
  );

  const whenCard = (
    <Card title="When to tap" aside={<span className="text-meta text-faint">Pattern</span>}>
      {EVENTS.map((e, i) => {
        const ev = events[e.id];
        return (
          <Row key={e.id} first={i === 0} title={e.name} detail={e.detail}>
            <div className={cn("flex items-center gap-3", e.later && "opacity-60")}>
              <PatternSelect
                label={`Pattern for ${e.name.toLowerCase()}`}
                value={ev.pattern}
                disabled={e.later}
                onChange={(p) => {
                  setShown(p);
                  setPlayKey((k) => k + 1);
                  set(`haptics.events.${e.id}.pattern`, p);
                }}
              />
              <Toggle
                label={e.name}
                checked={!e.later && ev.on}
                disabled={e.later}
                onChange={(on) => set(`haptics.events.${e.id}.on`, on)}
              />
            </div>
          </Row>
        );
      })}
    </Card>
  );

  return (
    <div className="@container">
      <div className="flex flex-col gap-3 px-4 pt-1 pb-4">
        <ErrorLine error={error ?? playError} />
        <div aria-busy={busy} className="grid grid-cols-1 items-start gap-4 @min-[54rem]:grid-cols-2">
          <div className="flex min-w-0 flex-col gap-4">
            {strengthCard}
            {tiles}
          </div>
          <div className="flex min-w-0 flex-col gap-4">{whenCard}</div>
        </div>
      </div>
    </div>
  );
}
