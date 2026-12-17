import { cn } from "@/lib/utils";

/** The orange dot that pulses while HeyMouse is working; grey when not. */
export function LiveDot({ on = true, className }: { on?: boolean; className?: string }) {
  return (
    <span className={cn("relative size-2 flex-none rounded-full", on ? "bg-acc" : "bg-faint", className)}>
      {on && (
        <span className="absolute -inset-1 animate-ping-soft rounded-full border border-acc/60" aria-hidden="true" />
      )}
    </span>
  );
}
