// Original drawings of the mice HeyMouse knows, top-down, in the HeyMouse
// look: soft light shells on the off-white app, graphite in dark mode, the
// orange accent only where something is live. Drawn from each model's
// published control layout, not traced from any photo.
//
// Each drawing is an SVG string so one source feeds the app and the preview
// script (scripts/mouse-preview.mts). Every control is tagged with
// data-slot, and `lit` paints that control in the accent colour.

export type Tone = "light" | "dark";
export type Slot =
  | "left"
  | "right"
  | "middle"
  | "mode-shift"
  | "thumb-wheel"
  | "forward"
  | "back"
  | "haptic-panel"
  | "gesture";

export type DrawOptions = { tone: Tone; lit?: Slot | null; id: string };

type Palette = {
  shellHi: string;
  shellMid: string;
  shellLo: string;
  shellEdge: string;
  restHi: string;
  restMid: string;
  restLo: string;
  keyHi: string;
  keyLo: string;
  wellHi: string;
  wellLo: string;
  metal: [string, string, string, string, string];
  ink: string;
  gloss: string;
  glossOpacity: number;
  line: number;
  shadow: number;
};

const ACC = "#FF5A1F";

const PALETTES: Record<Tone, Palette> = {
  // Pale shell that sits on the app's off-white.
  light: {
    shellHi: "#FFFFFF",
    shellMid: "#F3F3F4",
    shellLo: "#D6D6DA",
    shellEdge: "#C9C9CE",
    restHi: "#EAEAEC",
    restMid: "#DCDCE0",
    restLo: "#C9C9CE",
    keyHi: "#FBFBFC",
    keyLo: "#DADADE",
    wellHi: "#C4C4C9",
    wellLo: "#E7E7EA",
    metal: ["#6E6E75", "#B9B9BF", "#F6F6F8", "#C4C4CA", "#5E5E65"],
    ink: "#0B0B0C",
    gloss: "#FFFFFF",
    glossOpacity: 0.75,
    line: 0.2,
    shadow: 0.16,
  },
  // Graphite shell for the dark window.
  dark: {
    shellHi: "#55555B",
    shellMid: "#3A3A3F",
    shellLo: "#232327",
    shellEdge: "#1A1A1D",
    restHi: "#2E2E33",
    restMid: "#26262A",
    restLo: "#1C1C1F",
    keyHi: "#4A4A50",
    keyLo: "#303035",
    wellHi: "#141416",
    wellLo: "#26262A",
    metal: ["#3E3E44", "#7C7C84", "#C9C9CF", "#85858C", "#38383D"],
    ink: "#000000",
    gloss: "#FFFFFF",
    glossOpacity: 0.12,
    line: 0.55,
    shadow: 0.5,
  },
};

const LINE_LIGHT_DARK = (p: Palette) => `stroke="${p.ink}" stroke-opacity="${p.line}" stroke-width="1"`;

function litOverlay(on: boolean, shape: string): string {
  if (!on) return "";
  // The same shape again, washed in the accent with a soft ring.
  return shape
    .replace(/fill="[^"]*"/, `fill="${ACC}" fill-opacity=".32"`)
    .replace(/stroke="[^"]*"/, `stroke="${ACC}"`)
    .replace(/stroke-opacity="[^"]*"/, `stroke-opacity="1"`)
    .replace(/stroke-width="[^"]*"/, `stroke-width="2"`)
    .replace(/^<(\w+)/, `<$1 class="hm-lit"`);
}

/** A control: its shape, tagged, plus the accent copy when it is lit. */
function control(slot: Slot, lit: Slot | null | undefined, shape: string, extra = ""): string {
  return `<g data-slot="${slot}">${shape}${extra}${litOverlay(lit === slot, shape)}</g>`;
}

function grooves(x1: number, x2: number, y0: number, y1: number, step: number, p: Palette, op: number): string {
  let s = `<g stroke="${p.ink}" stroke-opacity="${op}" stroke-width="1">`;
  for (let y = y0; y <= y1; y += step) s += `<line x1="${x1}" x2="${x2}" y1="${y}" y2="${y}"/>`;
  return s + "</g>";
}

function metalDefs(id: string, p: Palette): string {
  const [a, b, c, d, e] = p.metal;
  return (
    `<linearGradient id="${id}-metal" x1="0" y1="0" x2="1" y2="0">` +
    `<stop offset="0" stop-color="${a}"/><stop offset=".22" stop-color="${b}"/><stop offset=".46" stop-color="${c}"/>` +
    `<stop offset=".62" stop-color="${d}"/><stop offset="1" stop-color="${e}"/></linearGradient>` +
    `<linearGradient id="${id}-metalv" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#FFFFFF" stop-opacity="0"/>` +
    `<stop offset=".5" stop-color="#FFFFFF" stop-opacity="0"/><stop offset="1" stop-color="#000000" stop-opacity=".25"/></linearGradient>`
  );
}

function commonDefs(id: string, p: Palette): string {
  return (
    `<linearGradient id="${id}-key" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="${p.keyHi}"/><stop offset="1" stop-color="${p.keyLo}"/></linearGradient>` +
    `<linearGradient id="${id}-well" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="${p.wellHi}"/><stop offset="1" stop-color="${p.wellLo}"/></linearGradient>` +
    `<filter id="${id}-b2" x="-20%" y="-20%" width="140%" height="140%"><feGaussianBlur stdDeviation="2"/></filter>` +
    `<filter id="${id}-b6" x="-30%" y="-30%" width="160%" height="160%"><feGaussianBlur stdDeviation="6"/></filter>` +
    `<filter id="${id}-b12" x="-40%" y="-40%" width="180%" height="180%"><feGaussianBlur stdDeviation="12"/></filter>` +
    metalDefs(id, p)
  );
}

/** A metal scroll wheel in its well, centred on cx. */
function wheel(id: string, p: Palette, cx: number, y: number, w: number, h: number, lit: Slot | null | undefined, r = w / 2): string {
  const well = `<rect x="${cx - w / 2 - 8}" y="${y - 8}" width="${w + 16}" height="${h + 16}" rx="${r + 8}" fill="url(#${id}-well)" ${LINE_LIGHT_DARK(p)}/>`;
  const x = cx - w / 2;
  const shape = `<rect x="${x}" y="${y}" width="${w}" height="${h}" rx="${r}" fill="url(#${id}-metal)" stroke="${p.ink}" stroke-opacity="${p.line}" stroke-width="1"/>`;
  const detail =
    `<clipPath id="${id}-wc"><rect x="${x}" y="${y}" width="${w}" height="${h}" rx="${r}"/></clipPath>` +
    `<g clip-path="url(#${id}-wc)">${grooves(x, x + w, y - 4, y + h + 4, 5, p, 0.28)}</g>` +
    `<rect x="${x}" y="${y}" width="${w}" height="${h}" rx="${r}" fill="url(#${id}-metalv)"/>`;
  return (
    well +
    `<rect x="${x}" y="${y}" width="${w}" height="${h}" rx="${r}" fill="${p.ink}" opacity=".22" filter="url(#${id}-b2)" transform="translate(0 3)"/>` +
    control("middle", lit, shape, detail)
  );
}

// ---------- MX Master 3 and 3S ----------

const MX_SHELL =
  "M238,22C292,20 326,34 334,78C340,118 332,170 338,230C346,300 352,380 334,440C316,494 270,520 212,520C168,520 120,512 84,496C50,482 26,458 26,426C26,394 40,372 62,356C84,340 104,318 112,286C120,240 122,170 132,110C144,48 184,24 238,22Z";
const MX_REST =
  "M112,286C104,318 84,340 62,356C40,372 26,394 26,426C26,458 50,482 84,496C110,508 130,514 150,516C166,420 152,320 112,286Z";
const MX_REST_EDGE = "M150,516C166,420 152,320 112,286";
// The click buttons end at this line; the palm starts behind it.
const MX_BUTTON_EDGE = "M126,215C182,237 286,237 340,207";
const MX_LEFT_BUTTON = "M238,22C184,24 144,48 132,110C126,146 124,182 126,215C160,228 200,234 238,235Z";
const MX_RIGHT_BUTTON = "M238,22C292,20 326,34 334,78C340,118 334,160 340,207C306,226 272,234 238,235Z";

export const MX_VIEWBOX = "-10 -10 372 560";

/** MX Master 3 and 3S, straight from above: the gesture button sits in the thumb rest. */
export function mxMaster({ tone, lit, id }: DrawOptions): string {
  const p = PALETTES[tone];
  const L = LINE_LIGHT_DARK(p);
  const defs =
    commonDefs(id, p) +
    `<radialGradient id="${id}-top" cx="270" cy="180" r="340" gradientUnits="userSpaceOnUse"><stop offset="0" stop-color="${p.shellHi}"/><stop offset=".42" stop-color="${p.shellMid}"/><stop offset=".8" stop-color="${p.shellLo}"/><stop offset="1" stop-color="${p.shellEdge}"/></radialGradient>` +
    `<linearGradient id="${id}-rest" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="${p.restHi}"/><stop offset=".6" stop-color="${p.restMid}"/><stop offset="1" stop-color="${p.restLo}"/></linearGradient>` +
    `<radialGradient id="${id}-pad" cx=".45" cy=".35" r=".7"><stop offset="0" stop-color="${p.keyHi}"/><stop offset="1" stop-color="${p.restMid}"/></radialGradient>` +
    `<clipPath id="${id}-clip"><path d="${MX_SHELL}"/></clipPath>` +
    `<clipPath id="${id}-rclip"><path d="${MX_REST}"/></clipPath>` +
    `<clipPath id="${id}-tw"><rect x="111" y="214" width="16" height="56" rx="8"/></clipPath>`;

  const shadow =
    `<path d="${MX_SHELL}" fill="${p.ink}" opacity="${p.shadow}" filter="url(#${id}-b12)" transform="translate(6 14)"/>` +
    `<path d="${MX_SHELL}" fill="${p.ink}" opacity="${p.shadow * 0.9}" filter="url(#${id}-b2)" transform="translate(1 3)"/>`;

  // Left and right click: the front of the shell, split down the middle.
  const leftShape = `<path d="${MX_LEFT_BUTTON}" fill="url(#${id}-top)" stroke="${p.ink}" stroke-opacity="0" stroke-width="1"/>`;
  const rightShape = `<path d="${MX_RIGHT_BUTTON}" fill="url(#${id}-top)" stroke="${p.ink}" stroke-opacity="0" stroke-width="1"/>`;

  const body =
    `<path d="${MX_SHELL}" fill="url(#${id}-top)"/>` +
    `<g clip-path="url(#${id}-clip)">` +
    control("left", lit, leftShape) +
    control("right", lit, rightShape) +
    `<path d="${MX_REST}" fill="url(#${id}-rest)"/>` +
    `<g clip-path="url(#${id}-rclip)"><path d="${MX_REST_EDGE}" fill="none" stroke="${p.ink}" stroke-opacity=".18" stroke-width="10" filter="url(#${id}-b6)"/></g>` +
    `<path d="${MX_REST_EDGE}" fill="none" stroke="${p.gloss}" stroke-opacity="${p.glossOpacity}" stroke-width="1.6" transform="translate(2 0)"/>` +
    `<path d="${MX_REST_EDGE}" fill="none" ${L}/>` +
    `<path d="${MX_SHELL}" fill="none" stroke="${p.ink}" stroke-opacity=".3" stroke-width="26" filter="url(#${id}-b12)"/>` +
    `<ellipse cx="366" cy="330" rx="46" ry="230" fill="${p.ink}" opacity=".08" filter="url(#${id}-b12)"/>` +
    `<ellipse cx="292" cy="150" rx="40" ry="110" fill="${p.gloss}" opacity="${p.glossOpacity}" filter="url(#${id}-b12)" transform="rotate(-6 292 150)"/>` +
    `<ellipse cx="178" cy="110" rx="24" ry="64" fill="${p.gloss}" opacity="${p.glossOpacity * 0.7}" filter="url(#${id}-b12)" transform="rotate(12 178 110)"/>` +
    `<path d="${MX_BUTTON_EDGE}" fill="none" stroke="${p.gloss}" stroke-opacity="${p.glossOpacity}" stroke-width="1.4" transform="translate(0 1.5)"/>` +
    `<path d="${MX_BUTTON_EDGE}" fill="none" ${L}/>` +
    `</g>` +
    // The split between the two buttons, in front of and behind the wheel.
    `<path d="M238,24L238,66" fill="none" ${L}/>` +
    `<path d="M238,24L238,66" fill="none" stroke="${p.gloss}" stroke-opacity="${p.glossOpacity}" stroke-width="1.2" transform="translate(1.4 0)"/>` +
    `<path d="M238,218L238,235" fill="none" ${L}/>`;

  const modeShift = control(
    "mode-shift",
    lit,
    `<rect x="229" y="190" width="18" height="22" rx="7" fill="url(#${id}-key)" ${L}/>`,
  );

  const thumbWheelShape = `<rect x="111" y="214" width="16" height="56" rx="8" fill="url(#${id}-metal)" ${L}/>`;
  const thumbWheel = control(
    "thumb-wheel",
    lit,
    thumbWheelShape,
    `<g clip-path="url(#${id}-tw)">${grooves(111, 127, 210, 274, 4, p, 0.26)}</g>`,
  );

  // Forward sits above back, both on the side under the thumb wheel.
  const forward = control(
    "forward",
    lit,
    `<rect x="97" y="283" width="12" height="30" rx="6" transform="rotate(34 103 298)" fill="url(#${id}-key)" ${L}/>`,
  );
  const back = control(
    "back",
    lit,
    `<rect x="78" y="309" width="12" height="30" rx="6" transform="rotate(42 84 324)" fill="url(#${id}-key)" ${L}/>`,
  );

  // The gesture button is the round key on the rest.
  const thumbRest = control(
    "gesture",
    lit,
    `<ellipse cx="74" cy="426" rx="18" ry="26" transform="rotate(-24 74 426)" fill="url(#${id}-pad)" ${L}/>`,
    `<g fill="${p.ink}" fill-opacity="${p.line * 0.6}">` +
      [-8, 0, 8].flatMap((dx) => [-10, 0, 10].map((dy) => `<circle cx="${74 + dx}" cy="${426 + dy}" r="1.1"/>`)).join("") +
      `</g>`,
  );

  const outline = `<path d="${MX_SHELL}" fill="none" stroke="${p.ink}" stroke-opacity="${p.line * 0.8}" stroke-width="1"/>`;

  return (
    `<svg xmlns="http://www.w3.org/2000/svg" viewBox="${MX_VIEWBOX}" role="img" aria-hidden="true"><defs>${defs}</defs>` +
    shadow +
    body +
    wheel(id, p, 238, 78, 26, 88, lit) +
    modeShift +
    thumbWheel +
    forward +
    back +
    thumbRest +
    outline +
    `</svg>`
  );
}

// ---------- MX Master 4 ----------
//
// Seen the way your hand meets it: from above and a little from the thumb
// side, so the top (both clicks, the wheel, mode shift) and the thumb side
// (thumb wheel, gesture, forward and back, the haptic panel on the thumb
// rest) all show at once. Proportions and control positions follow the
// MX Master 4's published layout: the gesture button sits in front of
// forward and back, under the front of the thumb wheel, and the haptic sense
// panel fills the thumb rest.

// The whole outline: top, thumb side and the thumb rest flaring out left.
const MX4_SHELL =
  "M176,34C205,30 240,30 265,31C300,32 336,42 358,54C374,63 384,76 386,94C389,130 384,170 384,198C386,240 396,290 398,346C400,400 392,440 375,478C358,512 326,536 288,542C262,546 236,546 212,538C150,512 100,474 64,436C34,404 18,372 18,338C18,304 28,274 46,250C66,224 92,208 114,204C116,170 124,130 134,96C142,68 154,46 176,34Z";
// The top: the clicks and the palm, up to the crease along the thumb side.
const MX4_TOP =
  "M176,34C205,30 240,30 265,31C300,32 336,42 358,54C374,63 384,76 386,94C389,130 384,170 384,198C386,240 396,290 398,346C400,400 392,440 375,478C358,512 326,536 288,542C262,546 242,540 228,528C206,502 184,452 168,394C161,352 158,300 157,250C156,180 156,100 158,58C158,46 164,38 176,34Z";
// The crease where the top turns down into the thumb side.
const MX4_CREASE = "M176,34C164,38 158,46 158,58C156,100 156,180 157,250C158,300 161,352 168,394C184,452 206,502 228,528";
// The thumb side: a band between the crease and the thumb rest.
const MX4_SIDE =
  MX4_CREASE + "C206,514 182,490 160,456C140,422 126,382 119,338C113,300 111,250 114,204C116,170 124,130 134,96C142,68 154,46 176,34Z";
// Where the thumb side meets the thumb rest.
const MX4_SIDE_BASE = "M114,204C111,250 113,300 119,338C126,382 140,422 160,456C182,490 206,514 228,528";
// The haptic sense panel: the dished pad that fills the thumb rest.
const MX4_PANEL =
  "M110,224C112,232 111,262 113,300C116,336 124,374 136,404C146,430 158,452 166,466C172,478 162,482 150,474C122,458 96,444 76,424C52,398 38,372 36,344C34,316 40,292 54,270C68,250 86,234 100,226C104,222 108,220 110,224Z";
// The rest's raised lip, just inside its outer edge.
const MX4_LIP = "M114,204C92,208 66,224 46,250C28,274 18,304 18,338C18,372 34,404 64,436C100,474 150,512 212,538";
// The clicks end here; the palm starts behind it.
const MX4_BUTTON_EDGE = "M157,216C214,208 300,200 384,198";
const MX4_LEFT = "M176,34C205,30 240,30 265,31L265,206C228,208 192,212 157,216C156,160 156,100 158,58C158,46 164,38 176,34Z";
const MX4_RIGHT = "M265,31C300,32 336,42 358,54C374,63 384,76 386,94C389,130 384,170 384,198C344,199 304,201 265,206Z";

// The Actions Ring mark on the MX Master 4's thumb panel: a circle of small
// raised dots, wide enough to show around the number that sits in it.
const RING_MARK = { x: 82, y: 292, r: 21, dots: 14 };

function ringMark(p: Palette, dark: boolean): string {
  const { x, y, r, dots } = RING_MARK;
  let out = `<circle cx="${x}" cy="${y}" r="${r + 5}" fill="${p.restHi}" fill-opacity=".35"/>`;
  for (let i = 0; i < dots; i++) {
    const a = (i / dots) * Math.PI * 2;
    const cx = (x + r * Math.cos(a)).toFixed(2);
    const cy = (y + r * Math.sin(a)).toFixed(2);
    out += `<circle cx="${cx}" cy="${cy}" r="2.1" fill="${p.ink}" fill-opacity="${dark ? 0.7 : 0.4}"/>`;
    out += `<circle cx="${cx}" cy="${cy}" r="1" fill="${p.gloss}" fill-opacity="${p.glossOpacity}" transform="translate(-.6 -.6)"/>`;
  }
  return out;
}

export const MX4_VIEWBOX = "0 14 412 550";

/** MX Master 4, from above and a little from the thumb side. */
export function mxMaster4({ tone, lit, id }: DrawOptions): string {
  const p = PALETTES[tone];
  const L = LINE_LIGHT_DARK(p);
  const dark = tone === "dark";
  const defs =
    commonDefs(id, p) +
    `<radialGradient id="${id}-top" cx="300" cy="170" r="380" gradientUnits="userSpaceOnUse"><stop offset="0" stop-color="${p.shellHi}"/><stop offset=".4" stop-color="${p.shellMid}"/><stop offset=".82" stop-color="${p.shellLo}"/><stop offset="1" stop-color="${p.shellEdge}"/></radialGradient>` +
    // The thumb side faces away from the light: darker toward the rest.
    `<linearGradient id="${id}-side" x1="160" y1="0" x2="112" y2="0" gradientUnits="userSpaceOnUse"><stop offset="0" stop-color="${p.shellLo}"/><stop offset="1" stop-color="${p.restLo}"/></linearGradient>` +
    `<linearGradient id="${id}-rest" x1="20" y1="220" x2="200" y2="520" gradientUnits="userSpaceOnUse"><stop offset="0" stop-color="${p.restHi}"/><stop offset=".55" stop-color="${p.restMid}"/><stop offset="1" stop-color="${p.restLo}"/></linearGradient>` +
    // The panel is a shallow dish: lighter where the thumb presses.
    `<radialGradient id="${id}-pad" cx="96" cy="300" r="190" gradientUnits="userSpaceOnUse"><stop offset="0" stop-color="${p.keyHi}"/><stop offset=".55" stop-color="${p.restHi}"/><stop offset="1" stop-color="${p.restMid}"/></radialGradient>` +
    `<linearGradient id="${id}-skey" x1="0" y1="0" x2="1" y2="0"><stop offset="0" stop-color="${p.keyLo}"/><stop offset="1" stop-color="${p.keyHi}"/></linearGradient>` +
    // Toward the back the thumb side melts into the rest, and its crease fades.
    `<linearGradient id="${id}-melt" x1="0" y1="330" x2="0" y2="470" gradientUnits="userSpaceOnUse"><stop offset="0" stop-color="${p.restMid}" stop-opacity="0"/><stop offset="1" stop-color="${p.restMid}" stop-opacity="1"/></linearGradient>` +
    `<linearGradient id="${id}-fadeInk" x1="0" y1="340" x2="0" y2="500" gradientUnits="userSpaceOnUse"><stop offset="0" stop-color="${p.ink}" stop-opacity="${p.line * 0.7}"/><stop offset="1" stop-color="${p.ink}" stop-opacity="0"/></linearGradient>` +
    `<linearGradient id="${id}-fadeGloss" x1="0" y1="340" x2="0" y2="500" gradientUnits="userSpaceOnUse"><stop offset="0" stop-color="${p.gloss}" stop-opacity="${p.glossOpacity}"/><stop offset="1" stop-color="${p.gloss}" stop-opacity="0"/></linearGradient>` +
    `<clipPath id="${id}-clip"><path d="${MX4_SHELL}"/></clipPath>` +
    `<clipPath id="${id}-tclip"><path d="${MX4_TOP}"/></clipPath>` +
    `<clipPath id="${id}-sclip"><path d="${MX4_SIDE}"/></clipPath>` +
    `<clipPath id="${id}-pclip"><path d="${MX4_PANEL}"/></clipPath>` +
    `<clipPath id="${id}-tw"><rect x="148" y="248" width="22" height="70" rx="9"/></clipPath>`;

  const shadow =
    `<path d="${MX4_SHELL}" fill="${p.ink}" opacity="${p.shadow}" filter="url(#${id}-b12)" transform="translate(8 16)"/>` +
    `<path d="${MX4_SHELL}" fill="${p.ink}" opacity="${p.shadow * 0.9}" filter="url(#${id}-b2)" transform="translate(1 3)"/>`;

  // The thumb rest, with its lip, then the haptic panel dished into it.
  const rest =
    `<path d="${MX4_SHELL}" fill="url(#${id}-rest)"/>` +
    `<g clip-path="url(#${id}-clip)">` +
    `<path d="${MX4_LIP}" fill="none" stroke="${p.ink}" stroke-opacity=".22" stroke-width="16" filter="url(#${id}-b6)"/>` +
    `<path d="${MX4_LIP}" fill="none" stroke="${p.gloss}" stroke-opacity="${p.glossOpacity * 0.9}" stroke-width="1.4" transform="translate(4 2)"/>` +
    `</g>`;

  const panelShape = `<path d="${MX4_PANEL}" fill="url(#${id}-pad)" ${L}/>`;
  // Fine rings of dimples spread from under the thumb, and the ring of
  // dots that marks where a press opens the Actions Ring.
  let rings = "";
  for (let r = 18; r <= 200; r += 9)
    rings += `<circle cx="104" cy="262" r="${r}" fill="none" stroke="${p.ink}" stroke-opacity="${dark ? 0.5 : 0.16}" stroke-width="1.5" stroke-linecap="round" stroke-dasharray="0.1 ${(4.2 + r * 0.012).toFixed(2)}"/>`;
  const panelDetail =
    `<g clip-path="url(#${id}-pclip)">` +
    `<path d="${MX4_SIDE_BASE}" fill="none" stroke="${p.ink}" stroke-opacity=".2" stroke-width="12" filter="url(#${id}-b6)" transform="translate(-2 0)"/>` +
    rings +
    `<path d="${MX4_PANEL}" fill="none" stroke="${p.gloss}" stroke-opacity="${p.glossOpacity * 0.7}" stroke-width="1.4" transform="translate(-1.5 1.5)"/>` +
    `</g>` +
    ringMark(p, dark);
  const panel = control("haptic-panel", lit, panelShape, panelDetail);

  // The thumb side, in shade, with its crease catching the light.
  const side =
    `<path d="${MX4_SIDE}" fill="url(#${id}-side)"/>` +
    `<g clip-path="url(#${id}-sclip)">` +
    `<path d="${MX4_CREASE}" fill="none" stroke="${p.gloss}" stroke-opacity="${p.glossOpacity * 0.35}" stroke-width="6" filter="url(#${id}-b2)" transform="translate(-4 0)"/>` +
    `<path d="${MX4_SIDE_BASE}" fill="none" stroke="${p.ink}" stroke-opacity="${dark ? 0.35 : 0.12}" stroke-width="14" filter="url(#${id}-b6)" transform="translate(3 0)"/>` +
    `<ellipse cx="136" cy="110" rx="22" ry="80" fill="${p.ink}" opacity="${dark ? 0.3 : 0.08}" filter="url(#${id}-b12)"/>` +
    `</g>` +
    `<path d="${MX4_SIDE}" fill="url(#${id}-melt)"/>` +
    `<path d="${MX4_SIDE_BASE}" fill="none" stroke="url(#${id}-fadeInk)" stroke-width="1"/>`;

  // Left and right click, the front of the top split at the wheel.
  const key = (d: string) => `<path d="${d}" fill="url(#${id}-top)" stroke="${p.ink}" stroke-opacity="0" stroke-width="1"/>`;
  const top =
    `<path d="${MX4_TOP}" fill="url(#${id}-top)"/>` +
    `<g clip-path="url(#${id}-tclip)">` +
    control("left", lit, key(MX4_LEFT)) +
    control("right", lit, key(MX4_RIGHT)) +
    // Shade toward the edges, so the top reads as a dome.
    `<path d="${MX4_TOP}" fill="none" stroke="${p.ink}" stroke-opacity=".26" stroke-width="28" filter="url(#${id}-b12)"/>` +
    `<ellipse cx="410" cy="350" rx="40" ry="220" fill="${p.ink}" opacity=".1" filter="url(#${id}-b12)"/>` +
    `<ellipse cx="300" cy="330" rx="62" ry="150" fill="${p.gloss}" opacity="${p.glossOpacity * 0.8}" filter="url(#${id}-b12)" transform="rotate(-6 300 330)"/>` +
    `<ellipse cx="328" cy="118" rx="30" ry="70" fill="${p.gloss}" opacity="${p.glossOpacity}" filter="url(#${id}-b12)" transform="rotate(-10 328 118)"/>` +
    `<ellipse cx="206" cy="112" rx="24" ry="66" fill="${p.gloss}" opacity="${p.glossOpacity * 0.6}" filter="url(#${id}-b12)"/>` +
    // The softer right flank, set off by a seam.
    `<path d="M380,236C392,300 394,392 374,458" fill="none" stroke="${p.ink}" stroke-opacity="${p.line * 0.6}" stroke-width="1"/>` +
    `<path d="M380,236C392,300 394,392 374,458" fill="none" stroke="${p.gloss}" stroke-opacity="${p.glossOpacity * 0.6}" stroke-width="1" transform="translate(-1.5 0)"/>` +
    // The clicks' rear edge, with a lit lip.
    `<path d="${MX4_BUTTON_EDGE}" fill="none" stroke="${p.gloss}" stroke-opacity="${p.glossOpacity}" stroke-width="1.4" transform="translate(0 1.5)"/>` +
    `<path d="${MX4_BUTTON_EDGE}" fill="none" ${L}/>` +
    `</g>` +
    // The crease, a fine highlight on the top's edge.
    `<path d="${MX4_CREASE}" fill="none" stroke="url(#${id}-fadeGloss)" stroke-width="1.4" transform="translate(1.2 0)"/>` +
    `<path d="${MX4_CREASE}" fill="none" stroke="url(#${id}-fadeInk)" stroke-width="1"/>` +
    // The split between the clicks, in front of and behind the wheel.
    `<path d="M265,33L265,84" fill="none" ${L}/>` +
    `<path d="M265,33L265,84" fill="none" stroke="${p.gloss}" stroke-opacity="${p.glossOpacity}" stroke-width="1.2" transform="translate(1.4 0)"/>` +
    `<path d="M265,192L265,206" fill="none" ${L}/>`;

  // Mode shift sits on the palm just behind the clicks, the battery light
  // behind it.
  const modeShift = control(
    "mode-shift",
    lit,
    `<rect x="255" y="229" width="20" height="23" rx="7" fill="url(#${id}-key)" ${L}/>`,
    `<rect x="258" y="232" width="14" height="6" rx="3" fill="${p.gloss}" opacity="${p.glossOpacity * 0.7}"/>`,
  );
  const led =
    `<circle cx="265" cy="274" r="3.2" fill="${p.wellHi}"/>` +
    `<circle cx="265" cy="274" r="1.6" fill="${dark ? "#6FD39A" : "#3FB877"}" opacity="${dark ? 0.8 : 0.9}"/>`;

  // The thumb wheel, at the top of the thumb side where it meets the top.
  const thumbWell = `<rect x="142" y="242" width="34" height="82" rx="14" fill="url(#${id}-well)" ${L}/>`;
  const thumbWheelShape = `<rect x="148" y="248" width="22" height="70" rx="9" fill="url(#${id}-metal)" ${L}/>`;
  const thumbWheel =
    thumbWell +
    `<rect x="148" y="248" width="22" height="70" rx="9" fill="${p.ink}" opacity=".22" filter="url(#${id}-b2)" transform="translate(1 3)"/>` +
    control(
      "thumb-wheel",
      lit,
      thumbWheelShape,
      `<g clip-path="url(#${id}-tw)">${grooves(148, 170, 246, 320, 4, p, 0.26)}` +
        `<rect x="148" y="280" width="22" height="6" fill="${p.ink}" opacity=".28"/>` +
        `<rect x="148" y="248" width="22" height="70" fill="url(#${id}-metalv)"/></g>`,
    );

  // Gesture, forward and back: slim keys along the thumb side. Gesture sits
  // on its own at the front; forward and back are a pair behind it.
  const sideKey = (x: number, y: number, h: number, a: number) =>
    `<rect x="${x - 6.5}" y="${y - h / 2}" width="13" height="${h}" rx="6.5" transform="rotate(${a} ${x} ${y})" fill="url(#${id}-skey)" ${L}/>`;
  const sideGloss = (x: number, y: number, h: number, a: number) =>
    `<rect x="${x + 1}" y="${y - h / 2 + 4}" width="2.4" height="${h - 8}" rx="1.2" transform="rotate(${a} ${x} ${y})" fill="${p.gloss}" opacity="${p.glossOpacity * 0.8}"/>`;
  // Each key sits in its own cut in the shell.
  const sideGap = (x: number, y: number, h: number, a: number) =>
    `<rect x="${x - 8.5}" y="${y - h / 2 - 2}" width="17" height="${h + 4}" rx="8.5" transform="rotate(${a} ${x} ${y})" fill="${p.wellHi}" opacity="${dark ? 0.9 : 0.75}"/>`;
  const sideShadow = (x: number, y: number, h: number, a: number) =>
    `<rect x="${x - 6.5}" y="${y - h / 2}" width="13" height="${h}" rx="6.5" transform="translate(-2 2) rotate(${a} ${x} ${y})" fill="${p.ink}" opacity=".2" filter="url(#${id}-b2)"/>`;
  const keys: [Slot, number, number, number, number][] = [
    ["gesture", 122, 226, 36, -3],
    ["forward", 126, 275, 42, -5],
    ["back", 133, 321, 42, -9],
  ];
  const sideKeys = keys
    .map(([slot, x, y, h, a]) => sideGap(x, y, h, a) + sideShadow(x, y, h, a) + control(slot, lit, sideKey(x, y, h, a), sideGloss(x, y, h, a)))
    .join("");

  const outline = `<path d="${MX4_SHELL}" fill="none" stroke="${p.ink}" stroke-opacity="${p.line * 0.8}" stroke-width="1"/>`;

  return (
    `<svg xmlns="http://www.w3.org/2000/svg" viewBox="${MX4_VIEWBOX}" role="img" aria-hidden="true"><defs>${defs}</defs>` +
    shadow +
    rest +
    panel +
    side +
    top +
    wheel(id, p, 265, 98, 32, 88, lit, 11) +
    modeShift +
    led +
    thumbWheel +
    sideKeys +
    outline +
    `</svg>`
  );
}

// ---------- Any other mouse ----------

const GEN_SHELL =
  "M180,20C252,20 300,62 306,150C312,240 314,330 300,410C286,484 238,520 180,520C122,520 74,484 60,410C46,330 48,240 54,150C60,62 108,20 180,20Z";
const GEN_LEFT = "M180,20C108,20 60,62 54,150C52,180 51,205 52,226C92,240 136,246 180,246Z";
const GEN_RIGHT = "M180,20C252,20 300,62 306,150C308,180 309,205 308,226C268,240 224,246 180,246Z";

export const GENERIC_VIEWBOX = "0 0 360 540";

/**
 * A plain mouse: two buttons and a wheel. Shown for a model HeyMouse has no
 * drawing of yet, so it never claims controls that mouse might not have.
 */
export function genericMouse({ tone, lit, id }: DrawOptions): string {
  const p = PALETTES[tone];
  const L = LINE_LIGHT_DARK(p);
  const defs =
    commonDefs(id, p) +
    `<radialGradient id="${id}-top" cx="220" cy="170" r="360" gradientUnits="userSpaceOnUse"><stop offset="0" stop-color="${p.shellHi}"/><stop offset=".45" stop-color="${p.shellMid}"/><stop offset=".85" stop-color="${p.shellLo}"/><stop offset="1" stop-color="${p.shellEdge}"/></radialGradient>` +
    `<clipPath id="${id}-clip"><path d="${GEN_SHELL}"/></clipPath>`;
  const key = (d: string) => `<path d="${d}" fill="url(#${id}-top)" stroke="${p.ink}" stroke-opacity="0" stroke-width="1"/>`;
  return (
    `<svg xmlns="http://www.w3.org/2000/svg" viewBox="${GENERIC_VIEWBOX}" role="img" aria-hidden="true"><defs>${defs}</defs>` +
    `<path d="${GEN_SHELL}" fill="${p.ink}" opacity="${p.shadow}" filter="url(#${id}-b12)" transform="translate(4 14)"/>` +
    `<path d="${GEN_SHELL}" fill="url(#${id}-top)"/>` +
    `<g clip-path="url(#${id}-clip)">` +
    control("left", lit, key(GEN_LEFT)) +
    control("right", lit, key(GEN_RIGHT)) +
    `<path d="${GEN_SHELL}" fill="none" stroke="${p.ink}" stroke-opacity=".28" stroke-width="26" filter="url(#${id}-b12)"/>` +
    `<ellipse cx="236" cy="140" rx="40" ry="100" fill="${p.gloss}" opacity="${p.glossOpacity}" filter="url(#${id}-b12)"/>` +
    `<path d="M52,226C92,240 136,246 180,246C224,246 268,240 308,226" fill="none" ${L}/>` +
    `</g>` +
    `<path d="M180,22L180,72" fill="none" ${L}/>` +
    `<path d="M180,190L180,246" fill="none" ${L}/>` +
    wheel(id, p, 180, 86, 24, 80, lit) +
    `<path d="${GEN_SHELL}" fill="none" stroke="${p.ink}" stroke-opacity="${p.line * 0.8}" stroke-width="1"/>` +
    `</svg>`
  );
}
