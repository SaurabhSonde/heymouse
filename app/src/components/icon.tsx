// The HeyMouse icon set, from the app design: 24px grid, 1.6px round strokes.
import type { SVGProps } from "react";
import { cn } from "@/lib/utils";

const paths = {
  image: `<rect x="3.5" y="4.5" width="17" height="15" rx="3.5"/><circle cx="9" cy="9.5" r="1.6"/><path d="M4 17l4.5-4.5 3.5 3.5 3-3 5 5"/>`,
  updown: `<path d="M8.5 9.5L12 6l3.5 3.5M8.5 14.5L12 18l3.5-3.5"/>`,
  bolt: `<rect x="7" y="3.5" width="10" height="11" rx="2.5"/><path d="M9.5 14.5v4a1.5 1.5 0 0 0 1.5 1.5h2a1.5 1.5 0 0 0 1.5-1.5v-4"/><path d="M10.5 7.5h3"/>`,
  mouse: `<rect x="6.5" y="3" width="11" height="18" rx="5.5"/><path d="M12 7v3"/>`,
  buttons: `<path d="M9.5 9.5l9 3.6-3.7 1.6-1.6 3.7z"/><path d="M5 3.5v3M3.5 5h3M5.8 10.6L4.5 12M10.6 5.8L12 4.5"/>`,
  // A circle of dots, like the Actions Ring mark on the MX Master 4.
  ring: `<circle cx="20.00" cy="12.00" r=".5"/><circle cx="18.47" cy="16.70" r=".5"/><circle cx="14.47" cy="19.61" r=".5"/><circle cx="9.53" cy="19.61" r=".5"/><circle cx="5.53" cy="16.70" r=".5"/><circle cx="4.00" cy="12.00" r=".5"/><circle cx="5.53" cy="7.30" r=".5"/><circle cx="9.53" cy="4.39" r=".5"/><circle cx="14.47" cy="4.39" r=".5"/><circle cx="18.47" cy="7.30" r=".5"/><circle cx="12" cy="12" r="2.5"/>`,
  scroll: `<path d="M12 3.5v17M8.5 7L12 3.5 15.5 7M8.5 17l3.5 3.5 3.5-3.5"/>`,
  haptics: `<path d="M3 12h3l2-5 3 10 3-8 2 3h5"/>`,
  apps: `<rect x="4" y="4" width="7" height="7" rx="2"/><rect x="13" y="4" width="7" height="7" rx="2"/><rect x="4" y="13" width="7" height="7" rx="2"/><rect x="13" y="13" width="7" height="7" rx="2"/>`,
  sync: `<path d="M19.5 10.5A7.5 7.5 0 0 0 6 6.2L4.5 7.8"/><path d="M4.5 4v3.8h3.8"/><path d="M4.5 13.5A7.5 7.5 0 0 0 18 17.8l1.5-1.6"/><path d="M19.5 20v-3.8h-3.8"/>`,
  settings: `<path d="M4 7h9M17 7h3M4 17h3M11 17h9"/><circle cx="15" cy="7" r="2"/><circle cx="9" cy="17" r="2"/>`,
  sun: `<circle cx="12" cy="12" r="3.5"/><path d="M12 3v2M12 19v2M3 12h2M19 12h2M5.6 5.6l1.4 1.4M17 17l1.4 1.4M5.6 18.4L7 17M17 7l1.4-1.4"/>`,
  moon: `<path d="M19 14.5A7.5 7.5 0 0 1 9.5 5a7.5 7.5 0 1 0 9.5 9.5z"/>`,
  min: `<path d="M7 12h10"/>`,
  max: `<rect x="7" y="7" width="10" height="10" rx="1.5"/>`,
  close: `<path d="M7.5 7.5l9 9M16.5 7.5l-9 9"/>`,
  plus: `<path d="M12 5v14M5 12h14"/>`,
  check: `<path d="M5 12.5l4.5 4.5L19 7.5"/>`,
  search: `<circle cx="11" cy="11" r="6"/><path d="M20 20l-4.5-4.5"/>`,
  chev: `<path d="M9.5 6l6 6-6 6"/>`,
  arrow: `<path d="M5 12h14M13 6l6 6-6 6"/>`,
  up: `<path d="M12 19V5M6.5 10.5L12 5l5.5 5.5"/>`,
  down: `<path d="M12 5v14M6.5 13.5L12 19l5.5-5.5"/>`,
  left: `<path d="M19 12H5M10.5 6.5L5 12l5.5 5.5"/>`,
  right: `<path d="M5 12h14M13.5 6.5L19 12l-5.5 5.5"/>`,
  press: `<circle cx="12" cy="12" r="3.5"/><circle cx="12" cy="12" r="7.5" stroke-dasharray="2 3"/>`,
  info: `<circle cx="12" cy="12" r="8.5"/><path d="M12 11v5M12 7.8v.2"/>`,
  warn: `<path d="M12 4.5l8.5 15h-17z"/><path d="M12 10v4M12 16.8v.2"/>`,
  laptop: `<rect x="5" y="5" width="14" height="10" rx="1.5"/><path d="M3 19h18"/>`,
  desk: `<rect x="3" y="4" width="18" height="12" rx="1.5"/><path d="M9 20h6M12 16v4"/>`,
  reset: `<path d="M4.5 12a7.5 7.5 0 1 0 2.2-5.3"/><path d="M4.5 4v3.5H8"/>`,
  play: `<path d="M8 5.5l10.5 6.5L8 18.5z"/>`,
  download: `<path d="M12 4v11M7 10l5 5 5-5M5 20h14"/>`,
  bt: `<path d="M7 7.5l10 9-5 4v-17l5 4-10 9"/>`,
  shell: `<rect x="3" y="5" width="18" height="14" rx="2"/><path d="M7 10l3 2-3 2M12.5 15H17"/>`,
  globe: `<circle cx="12" cy="12" r="8.5"/><path d="M3.5 12h17M12 3.5c3 3.4 3 13.6 0 17M12 3.5c-3 3.4-3 13.6 0 17"/>`,
  folder: `<path d="M3.5 7.5a2 2 0 0 1 2-2h4l2 2h7a2 2 0 0 1 2 2v7a2 2 0 0 1-2 2h-13a2 2 0 0 1-2-2z"/>`,
  cloud: `<path d="M7 18.5a4 4 0 0 1-.4-8A5.5 5.5 0 0 1 17.3 9a4.75 4.75 0 0 1-.3 9.5z"/>`,
  file: `<path d="M14 3.5H7a2 2 0 0 0-2 2v13a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2V8.5z"/><path d="M14 3.5v5h5"/>`,
  help: `<circle cx="12" cy="12" r="8.5"/><path d="M9.6 9.5a2.5 2.5 0 0 1 4.8.8c0 1.7-2.4 2.2-2.4 3.7M12 16.8v.2"/>`,
  power: `<path d="M12 3.5v8M7 6.5a7 7 0 1 0 10 0"/>`,
  chain: `<path d="M10 14a4 4 0 0 0 5.7 0l3-3a4 4 0 0 0-5.7-5.7l-1 1"/><path d="M14 10a4 4 0 0 0-5.7 0l-3 3a4 4 0 0 0 5.7 5.7l1-1"/>`,
} as const;

export type IconName = keyof typeof paths;

export function Icon({ name, className, ...props }: { name: IconName } & SVGProps<SVGSVGElement>) {
  return (
    <svg
      viewBox="0 0 24 24"
      aria-hidden="true"
      className={cn("size-4 flex-none fill-none stroke-current stroke-[1.6] [stroke-linecap:round] [stroke-linejoin:round]", className)}
      dangerouslySetInnerHTML={{ __html: paths[name] }}
      {...props}
    />
  );
}
