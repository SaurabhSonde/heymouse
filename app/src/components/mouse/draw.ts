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
function wheel(id: string, p: Palette, cx: number, y: number, w: number, h: number, lit: Slot | null | undefined): string {
  const well = `<rect x="${cx - w / 2 - 8}" y="${y - 8}" width="${w + 16}" height="${h + 16}" rx="${(w + 16) / 2}" fill="url(#${id}-well)" ${LINE_LIGHT_DARK(p)}/>`;
  const x = cx - w / 2;
  const shape = `<rect x="${x}" y="${y}" width="${w}" height="${h}" rx="${w / 2}" fill="url(#${id}-metal)" stroke="${p.ink}" stroke-opacity="${p.line}" stroke-width="1"/>`;
  const detail =
    `<clipPath id="${id}-wc"><rect x="${x}" y="${y}" width="${w}" height="${h}" rx="${w / 2}"/></clipPath>` +
    `<g clip-path="url(#${id}-wc)">${grooves(x, x + w, y - 4, y + h + 4, 5, p, 0.28)}</g>` +
    `<rect x="${x}" y="${y}" width="${w}" height="${h}" rx="${w / 2}" fill="url(#${id}-metalv)"/>`;
  return (
    well +
    `<rect x="${x}" y="${y}" width="${w}" height="${h}" rx="${w / 2}" fill="${p.ink}" opacity=".22" filter="url(#${id}-b2)" transform="translate(0 3)"/>` +
    control("middle", lit, shape, detail)
  );
}

// ---------- MX Master family (3, 3S, 4) ----------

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

/**
 * MX Master. `haptic` draws the MX Master 4's haptic sense panel on the
 * thumb rest; without it this is the MX Master 3 and 3S, whose gesture
 * button sits there instead.
 */
export function mxMaster({ tone, lit, id }: DrawOptions, haptic: boolean): string {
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

  let thumbRest: string;
  if (haptic) {
    // MX Master 4: the haptic sense panel fills the thumb rest; the gesture
    // button is the slim key at its front edge.
    const panel = `<rect x="52" y="384" width="54" height="78" rx="26" transform="rotate(-24 79 423)" fill="url(#${id}-pad)" ${L}/>`;
    const panelDetail =
      `<rect x="62" y="396" width="34" height="54" rx="17" transform="rotate(-24 79 423)" fill="none" stroke="${p.ink}" stroke-opacity="${p.line * 0.45}" stroke-width="1"/>` +
      `<circle cx="79" cy="423" r="3.6" fill="${ACC}"/>`;
    thumbRest =
      control("haptic-panel", lit, panel, panelDetail) +
      control(
        "gesture",
        lit,
        `<rect x="116" y="466" width="11" height="28" rx="5.5" transform="rotate(-14 121 480)" fill="url(#${id}-key)" ${L}/>`,
      );
  } else {
    // MX Master 3 and 3S: the gesture button is the round key on the rest.
    thumbRest = control(
      "gesture",
      lit,
      `<ellipse cx="74" cy="426" rx="18" ry="26" transform="rotate(-24 74 426)" fill="url(#${id}-pad)" ${L}/>`,
      `<g fill="${p.ink}" fill-opacity="${p.line * 0.6}">` +
        [-8, 0, 8].flatMap((dx) => [-10, 0, 10].map((dy) => `<circle cx="${74 + dx}" cy="${426 + dy}" r="1.1"/>`)).join("") +
        `</g>`,
    );
  }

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
