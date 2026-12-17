// shadcn's Slider, sized and coloured as in the app design: a 4px track with
// an ink fill and an 18px white thumb. The component file itself stays as
// shadcn wrote it.
//
// The value follows your hand while you drag, and is saved once, when you
// let go: every save sends the whole setup to the mouse again.
import { useEffect, useState } from "react";
import { Slider } from "@/components/ui/slider";

export function Range({
  value,
  min,
  max,
  step = 1,
  label,
  disabled,
  onLive,
  onCommit,
}: {
  value: number;
  min: number;
  max: number;
  step?: number;
  label: string;
  disabled?: boolean;
  /** Called on every move, for a live readout. */
  onLive?: (value: number) => void;
  onCommit: (value: number) => void;
}) {
  const [live, setLive] = useState(value);
  useEffect(() => setLive(value), [value]);
  const one = (v: number | readonly number[]) => (Array.isArray(v) ? v[0] : (v as number));
  return (
    <Slider
      aria-label={label}
      value={[live]}
      min={min}
      max={max}
      step={step}
      disabled={disabled}
      onValueChange={(v) => {
        setLive(one(v));
        onLive?.(one(v));
      }}
      onValueCommitted={(v) => {
        if (one(v) !== value) onCommit(one(v));
      }}
      className="hm-range"
    />
  );
}
