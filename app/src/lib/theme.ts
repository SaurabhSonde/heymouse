import { useCallback, useEffect, useState } from "react";
import { onPreviewMessage, preview } from "./preview";

export type Theme = "light" | "dark";
/** What the person picked: follow the desktop, or always one of the two. */
export type ThemePref = "system" | Theme;
const KEY = "heymouse.theme";

const media = () => window.matchMedia("(prefers-color-scheme: dark)");
const desktop = (): Theme => (media().matches ? "dark" : "light");

function stored(): ThemePref {
  // The landing page's preview sets the theme in its address, and never saves it.
  if (preview.theme) return preview.theme;
  const v = localStorage.getItem(KEY);
  return v === "light" || v === "dark" ? v : "system";
}

const resolve = (p: ThemePref): Theme => (p === "system" ? desktop() : p);

/** Applies the theme before React draws, so the window never flashes the wrong one. */
export function applyInitialTheme() {
  document.documentElement.classList.toggle("dark", resolve(stored()) === "dark");
}

/**
 * Light or dark. Follows the desktop until the person picks one, in Settings
 * or with the top bar toggle; their pick is remembered.
 */
export function useTheme() {
  const [pref, setPrefState] = useState<ThemePref>(stored);
  const [system, setSystem] = useState<Theme>(desktop);
  const theme = pref === "system" ? system : pref;

  useEffect(() => {
    document.documentElement.classList.toggle("dark", theme === "dark");
  }, [theme]);

  useEffect(() => {
    const m = media();
    const follow = () => setSystem(m.matches ? "dark" : "light");
    m.addEventListener("change", follow);
    return () => m.removeEventListener("change", follow);
  }, []);

  const setPref = useCallback((p: ThemePref) => {
    if (preview.theme) {
      // The landing page's preview: change it, but leave the saved choice alone.
    } else if (p === "system") localStorage.removeItem(KEY);
    else localStorage.setItem(KEY, p);
    setPrefState(p);
  }, []);

  // The landing page's preview follows the page's light or dark mode.
  useEffect(
    () =>
      onPreviewMessage((m) => {
        if (m.theme) setPrefState(m.theme);
      }),
    [],
  );

  /** The top bar toggle: the other one of light and dark, kept as a pick. */
  const toggle = useCallback(() => setPref(theme === "dark" ? "light" : "dark"), [setPref, theme]);

  return { theme, pref, setPref, toggle };
}
