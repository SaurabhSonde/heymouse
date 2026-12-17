import type { Metadata, Viewport } from "next";
import type { ReactNode } from "react";
import { DESCRIPTION, NAME, SHARE_DESCRIPTION, SITE_URL, TITLE } from "../site";
import { geist, geistMono } from "../fonts";
import "../styles.css";

export const metadata: Metadata = {
  metadataBase: new URL(SITE_URL),
  title: TITLE,
  description: DESCRIPTION,
  applicationName: NAME,
  alternates: { canonical: "/" },
  keywords: ["Linux mouse app", "Logitech Options+ for Linux", "MX Master", "Logitech Linux", "mouse buttons", "haptics", "GNOME", "Wayland"],
  // The share image comes from src/app/opengraph-image.png and
  // twitter-image.png, which Next adds with their sizes and alt text.
  openGraph: {
    type: "website",
    url: "/",
    siteName: NAME,
    title: TITLE,
    description: SHARE_DESCRIPTION,
    locale: "en_US",
  },
  twitter: { card: "summary_large_image", title: TITLE, description: SHARE_DESCRIPTION },
  robots: { index: true, follow: true },
  formatDetection: { telephone: false },
};

export const viewport: Viewport = {
  width: "device-width",
  initialScale: 1,
  viewportFit: "cover",
  // One colour, which the page switches with its theme (Page.setTheme).
  themeColor: "#FBFBFA",
  colorScheme: "light dark",
};

// Before the first paint: the saved theme and motion choice (or the
// system's), so a dark page never flashes light. The page's script keeps
// these classes in step afterwards.
const BOOT = `(function () {
  var d = document.documentElement, t = null, m = null;
  try { t = localStorage.getItem("heymouse-theme"); m = localStorage.getItem("heymouse-motion"); } catch (e) {}
  var mq = function (q) { return !!(window.matchMedia && window.matchMedia(q).matches); };
  var dark = t ? t === "dark" : mq("(prefers-color-scheme: dark)");
  var calm = m ? m === "calm" : mq("(prefers-reduced-motion: reduce)");
  if (dark) { d.classList.add("dark"); d.style.colorScheme = "dark"; }
  if (calm) d.classList.add("calm");
})();`;

export default function RootLayout({ children }: { children: ReactNode }) {
  return (
    // The boot script changes <html>'s class and style before React starts.
    <html lang="en" className={`${geist.variable} ${geistMono.variable}`} suppressHydrationWarning>
      <head>
        <script dangerouslySetInnerHTML={{ __html: BOOT }} />
      </head>
      <body>{children}</body>
    </html>
  );
}
