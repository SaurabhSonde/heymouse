// The landing page (site/) shows this app in an iframe, on demo data. Only
// there, outside Tauri, the address can pick the first screen
// (`?screen=ring`), the theme (`?theme=dark`) and calm motion (`?calm=1`),
// and the page can change them later with messages. Inside the app none of
// this does anything.
import { inApp } from "./backend";
import type { ScreenId } from "./screens";
import type { Theme } from "./theme";

const SCREENS: ScreenId[] = ["overview", "buttons", "ring", "scroll", "haptics", "apps", "sync", "settings"];
const isScreen = (v: unknown): v is ScreenId => SCREENS.includes(v as ScreenId);
const isTheme = (v: unknown): v is Theme => v === "light" || v === "dark";

export type PreviewMessage = { screen?: ScreenId; theme?: Theme; calm?: boolean };

const params = inApp ? null : new URLSearchParams(location.search);

/** What the address asked for. Empty inside the app. */
export const preview: { screen: ScreenId | null; theme: Theme | null; calm: boolean } = {
  screen: isScreen(params?.get("screen")) ? (params!.get("screen") as ScreenId) : null,
  theme: isTheme(params?.get("theme")) ? (params!.get("theme") as Theme) : null,
  calm: params?.get("calm") === "1",
};

/** Shown inside another page of the same site: the landing page. */
const embedded = !inApp && window.parent !== window;

/** Calls `fn` with each message the landing page sends. Returns a stop function. */
export function onPreviewMessage(fn: (m: PreviewMessage) => void): () => void {
  if (!embedded) return () => {};
  const listen = (ev: MessageEvent) => {
    if (ev.source !== window.parent || ev.origin !== location.origin) return;
    const d = ev.data as ({ source?: string } & Record<string, unknown>) | null;
    if (!d || d.source !== "heymouse-site") return;
    fn({
      screen: isScreen(d.screen) ? d.screen : undefined,
      theme: isTheme(d.theme) ? d.theme : undefined,
      calm: typeof d.calm === "boolean" ? d.calm : undefined,
    });
  };
  window.addEventListener("message", listen);
  return () => window.removeEventListener("message", listen);
}

/** Tells the landing page which screen is showing, so its caption follows. */
export function tellPage(m: { screen: ScreenId; ready?: boolean }) {
  if (embedded) window.parent.postMessage({ source: "heymouse-preview", ...m }, location.origin);
}

function setCalm(on: boolean) {
  document.documentElement.classList.toggle("calm", on);
}
if (!inApp) {
  setCalm(preview.calm);
  onPreviewMessage((m) => {
    if (m.calm !== undefined) setCalm(m.calm);
  });
}
