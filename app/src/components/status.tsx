import { cn } from "@/lib/utils";

export type Tone = "ok" | "plain" | "warn";

/** A small pill: "ok" with an orange dot, "plain" grey, "warn" orange. */
export function Status({ tone, children }: { tone: Tone; children: React.ReactNode }) {
  return (
    <span
      className={cn(
        "inline-flex h-6 flex-none items-center gap-1.5 rounded-full px-2.5 text-caption font-medium whitespace-nowrap",
        tone === "ok" && "bg-ink/5.5 text-ink",
        tone === "plain" && "bg-ink/5.5 text-sub",
        tone === "warn" && "bg-acc/10 text-acc-ink",
      )}
    >
      {tone === "ok" && <span className="size-1.5 rounded-full bg-acc" aria-hidden="true" />}
      {children}
    </span>
  );
}
