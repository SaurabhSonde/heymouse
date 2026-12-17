// The window's own controls. The app draws its own title bar so the window
// can have the design's rounded corners; in a browser these do nothing.
import { useEffect, useState } from "react";
import { getCurrentWindow, type Window } from "@tauri-apps/api/window";

/** Tauri keeps this type private, so take it from the method that uses it. */
export type ResizeDirection = Parameters<Window["startResizeDragging"]>[0];
import { inApp } from "./backend";

const win = () => getCurrentWindow();

export const minimize = () => (inApp ? win().minimize() : Promise.resolve());
export const toggleMaximize = () => (inApp ? win().toggleMaximize() : Promise.resolve());
export const close = () => (inApp ? win().close() : Promise.resolve());
export const show = () => (inApp ? win().show() : Promise.resolve());
export const startResize = (dir: ResizeDirection) => (inApp ? win().startResizeDragging(dir) : Promise.resolve());

/** True while the window fills the screen, so its corners go square. */
export function useMaximized() {
  const [max, setMax] = useState(false);
  useEffect(() => {
    if (!inApp) return;
    let stop: (() => void) | undefined;
    let gone = false;
    const read = () => void win().isMaximized().then((m) => !gone && setMax(m));
    read();
    void win()
      .onResized(read)
      .then((un) => (gone ? un() : (stop = un)));
    return () => {
      gone = true;
      stop?.();
    };
  }, []);
  return max;
}
