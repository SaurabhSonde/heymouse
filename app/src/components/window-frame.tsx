import type { ReactNode } from "react";
import { cn } from "@/lib/utils";
import { type ResizeDirection, startResize, useMaximized } from "@/lib/window";

// Invisible strips along the edges and corners that resize the window,
// since it has no system frame of its own.
const EDGES: { dir: ResizeDirection; cls: string }[] = [
  { dir: "North", cls: "inset-x-3 top-0 h-1.5 cursor-n-resize" },
  { dir: "South", cls: "inset-x-3 bottom-0 h-1.5 cursor-s-resize" },
  { dir: "West", cls: "inset-y-3 left-0 w-1.5 cursor-w-resize" },
  { dir: "East", cls: "inset-y-3 right-0 w-1.5 cursor-e-resize" },
  { dir: "NorthWest", cls: "top-0 left-0 size-3 cursor-nw-resize" },
  { dir: "NorthEast", cls: "top-0 right-0 size-3 cursor-ne-resize" },
  { dir: "SouthWest", cls: "bottom-0 left-0 size-3 cursor-sw-resize" },
  { dir: "SouthEast", cls: "bottom-0 right-0 size-3 cursor-se-resize" },
];

/** The window's element, for sheets and toasts that must stay inside its rounded corners. */
export const WINDOW_ID = "hm-window";

/** The rounded 20px window. Square when maximized. */
export function WindowFrame({ children }: { children: ReactNode }) {
  const maximized = useMaximized();
  return (
    <div
      id={WINDOW_ID}
      className={cn(
        "relative flex h-full w-full overflow-hidden bg-base p-2 shadow-win",
        maximized ? "rounded-none" : "rounded-3xl",
      )}
    >
      {children}
      {!maximized &&
        EDGES.map((e) => (
          <div
            key={e.dir}
            aria-hidden="true"
            className={cn("absolute z-50", e.cls)}
            onMouseDown={(ev) => {
              if (ev.button === 0) void startResize(e.dir);
            }}
          />
        ))}
    </div>
  );
}
