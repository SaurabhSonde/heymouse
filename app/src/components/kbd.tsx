import type { ReactNode } from "react";
import { cn } from "@/lib/utils";

/** A key cap, for keyboard shortcuts. */
export function Kbd({ children, size = "sm" }: { children: ReactNode; size?: "sm" | "lg" }) {
  return (
    <kbd
      className={cn(
        "inline-flex items-center justify-center rounded-md bg-base font-mono font-normal text-sub shadow-[0_0_0_1px_rgb(var(--line)/0.09),0_1px_0_rgb(var(--line)/0.08)]",
        size === "sm" ? "h-5 min-w-5 px-1.5 text-micro" : "h-8 min-w-8 px-2.5 text-small text-ink",
      )}
    >
      {children}
    </kbd>
  );
}
