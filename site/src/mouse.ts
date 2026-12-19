// The mouse on the page is the settings app's own drawing of the MX Master 4
// (app/src/components/mouse/draw.ts), so the site and the app show the same
// mouse. It is an original drawing, not a photo or a render of the product.
//
// The page shows it three times: in the hero, beside the app profiles and in
// the haptics card. Each copy needs its own ids, so `p` is a prefix for the
// gradients, filters and clip paths. Every copy has the light finish and the
// graphite one; styles.css shows the one that matches the page's theme.

import { MX4_VIEWBOX, mxMaster4 } from "../../app/src/components/mouse/draw";

/** Where the haptic panel's ring of dots sits, in the drawing's own units. */
const RING = { x: 82, y: 292 };

// Rings that spread from the haptic panel while the hero points at it.
const RIPPLE =
  `<g class="g-ripples"><circle cx="${RING.x}" cy="${RING.y}" r="26" fill="none" stroke="#FF5A1F" stroke-width="1.5" class="g-ripple"></circle>` +
  `<circle cx="${RING.x}" cy="${RING.y}" r="26" fill="none" stroke="#FF5A1F" stroke-width="1" class="g-ripple g-ripple-2"></circle></g>`;

function tone(p: string, t: "light" | "dark", hero: boolean): string {
  const id = `${p}${t[0]}`;
  let svg = mxMaster4({ tone: t, id });
  // Fit the drawing into the 400 by 540 box the page places it in.
  svg = svg.replace(/^<svg[^>]*>/, `<svg x="0" y="0" width="400" height="540" viewBox="${MX4_VIEWBOX}" overflow="visible">`);
  if (hero) {
    // The main wheel's ribs turn, and the panel ripples, when the hero
    // points at them.
    svg = svg.replace(`<g clip-path="url(#${id}-wc)"><g `, `<g clip-path="url(#${id}-wc)"><g class="g-ribs" `);
    svg = svg.replace(/<\/svg>$/, RIPPLE + "</svg>");
  }
  return `<g class="m-${t}">${svg}</g>`;
}

/** Both finishes of the drawing, in a 400 by 540 box. The hero copy has the
 * turning wheel ribs and the ripple around the haptic panel. */
export function mouseSvg(p: string, hero = false): string {
  return tone(p, "light", hero) + tone(p, "dark", hero);
}

/** Turns a point in the drawing's own units into the page's 400 by 540 box. */
export function toBox(x: number, y: number): [number, number] {
  const [vx, vy, vw, vh] = MX4_VIEWBOX.split(" ").map(Number) as [number, number, number, number];
  const s = Math.min(400 / vw, 540 / vh);
  return [(x - vx) * s + (400 - vw * s) / 2, (y - vy) * s + (540 - vh * s) / 2];
}
