import { useId, useMemo } from "react";
import type { Slot } from "@/components/mouse/draw";
import type { Model } from "@/components/mouse/models";
import { cn } from "@/lib/utils";

function Drawing({ model, tone, lit, className }: { model: Model; tone: "light" | "dark"; lit: Slot | null; className: string }) {
  // Gradient ids must be unique on the page, as the sidebar and the Overview
  // both draw the mouse.
  const id = `m${useId().replace(/[^a-zA-Z0-9]/g, "")}${tone[0]}`;
  const svg = useMemo(() => model.draw({ tone, lit, id }), [model, tone, lit, id]);
  return <span className={className} dangerouslySetInnerHTML={{ __html: svg }} />;
}

/**
 * An original drawing of the connected mouse, in the light or graphite
 * finish to match the window, with `lit` washed in the accent colour.
 */
export function MousePicture({ model, lit = null, className }: { model: Model; lit?: Slot | null; className?: string }) {
  const box = "absolute inset-0 [&>svg]:block [&>svg]:size-full [&>svg]:overflow-visible";
  return (
    <span aria-hidden="true" className={cn("pointer-events-none relative block select-none", className)}>
      <Drawing model={model} tone="light" lit={lit} className={cn(box, "dark:hidden")} />
      <Drawing model={model} tone="dark" lit={lit} className={cn(box, "hidden dark:block")} />
    </span>
  );
}
