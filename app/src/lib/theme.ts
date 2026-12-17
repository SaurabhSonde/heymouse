import { useCallback, useEffect, useState } from "react";

export type Theme = "light" | "dark";
const KEY = "heymouse.theme";

const media = () => window.matchMedia("(prefers-color-scheme: dark)");

function stored(): Theme | null {
  const v = localStorage.getItem(KEY);
  return v === "light" || v === "dark" ? v : null;
}

/** Applies the theme before React draws, so the window never flashes the wrong one. */
export function applyInitialTheme() {
  const t = stored() ?? (media().matches ? "dark" : "light");
  document.documentElement.classList.toggle("dark", t === "dark");
}

/**
 * Light or dark. Follows the desktop until the person picks one with the
 * toggle; their pick is remembered.
 */
export function useTheme() {
  const [theme, setTheme] = useState<Theme>(() => stored() ?? (media().matches ? "dark" : "light"));

  useEffect(() => {
    document.documentElement.classList.toggle("dark", theme === "dark");
  }, [theme]);

  useEffect(() => {
    const m = media();
    const follow = () => {
      if (!stored()) setTheme(m.matches ? "dark" : "light");
    };
    m.addEventListener("change", follow);
    return () => m.removeEventListener("change", follow);
  }, []);

  const toggle = useCallback(() => {
    setTheme((t) => {
      const next = t === "dark" ? "light" : "dark";
      localStorage.setItem(KEY, next);
      return next;
    });
  }, []);

  return { theme, toggle };
}
