import localFont from "next/font/local";

// Geist and Geist Mono, the Latin variable files from Fontsource. next/font
// serves them from this site, preloads them so text never waits on the CSS
// file to find them, and adds a size-matched fallback so nothing shifts when
// they arrive. The CSS reads them as var(--font-geist) and
// var(--font-geist-mono) (src/styles.css).
export const geist = localFont({
  src: "../node_modules/@fontsource-variable/geist/files/geist-latin-wght-normal.woff2",
  weight: "100 900",
  style: "normal",
  display: "swap",
  variable: "--font-geist",
});

export const geistMono = localFont({
  src: "../node_modules/@fontsource-variable/geist-mono/files/geist-mono-latin-wght-normal.woff2",
  weight: "100 900",
  style: "normal",
  display: "swap",
  variable: "--font-geist-mono",
  // Fallback metrics come from a monospace system font.
  adjustFontFallback: false,
  fallback: ["ui-monospace", "SFMono-Regular", "monospace"],
});
