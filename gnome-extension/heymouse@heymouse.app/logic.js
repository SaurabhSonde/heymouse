// Pure helpers for the extension: no GNOME imports, so they run under
// node for the tests in ../tests.

/** Names for the eight ring slots, clockwise from the top. */
export const DIRECTIONS = [
    'Up', 'Up right', 'Right', 'Down right',
    'Down', 'Down left', 'Left', 'Up left',
];

/** Ring sizes, as the settings app names them. */
export const SIZES = {S: 0.82, M: 1, L: 1.18};

/**
 * Measurements of the ring at size 1, in logical pixels, taken from the
 * app design (a 420 px ring drawn in a 460 unit box).
 */
export const RING = {
    diameter: 420,
    disc: 206.3, // 226 of 460
    shadow: 24, // room around the ring for the disc's shadow
    slotRadius: 160.7, // 176 of 460
    slotWidth: 140,
    slotHeight: 40,
    hub: 128,
    sectorInner: 65.7, // 72 of 460
    sectorOuter: 199, // 218 of 460
    hubDash: 65.7,
    spokeInner: 69.4, // 76 of 460
    spokeOuter: 195.4, // 214 of 460
    margin: 12, // kept clear of the screen edge
};

/** Angle in radians of slot `i`: 0 is straight up, going clockwise. */
export function slotAngle(i) {
    return (-90 + i * 45) * Math.PI / 180;
}

/** Centre of slot `i` relative to the ring's centre. */
export function slotCentre(i, scale = 1) {
    const a = slotAngle(i);
    const r = RING.slotRadius * scale;
    return [r * Math.cos(a), r * Math.sin(a)];
}

/**
 * How far the ring reaches from its centre, left-right and up-down. The
 * side slots stick out past the disc, so it's wider than it is tall.
 */
export function ringReach(scale = 1) {
    const side = Math.max(RING.diameter / 2, RING.slotRadius + RING.slotWidth / 2);
    const top = Math.max(RING.diameter / 2, RING.slotRadius + RING.slotHeight / 2);
    return [side * scale, top * scale];
}

/**
 * Where the ring's centre goes: on the pointer, moved just enough that
 * everything it reaches ([halfWidth, halfHeight]) stays inside `area`
 * ({x, y, width, height}).
 */
export function placeRing(pointerX, pointerY, reach, area, margin = RING.margin) {
    const [hw, hh] = reach;
    const clamp = (v, lo, hi) => (hi < lo ? (lo + hi) / 2 : Math.min(Math.max(v, lo), hi));
    const x = clamp(pointerX, area.x + margin + hw, area.x + area.width - margin - hw);
    const y = clamp(pointerY, area.y + margin + hh, area.y + area.height - margin - hh);
    return [Math.round(x), Math.round(y)];
}

/**
 * The eight labels the service sent, tidied: always eight entries, each
 * trimmed and kept to one short line. Anything missing is empty.
 */
export function ringLabels(labels) {
    const out = [];
    for (let i = 0; i < 8; i++) {
        const raw = Array.isArray(labels) && typeof labels[i] === 'string' ? labels[i] : '';
        // eslint-disable-next-line no-control-regex
        let s = raw.replace(/[\u0000-\u001f\u007f]+/g, ' ').trim();
        if (s.length > 40)
            s = `${s.slice(0, 39)}…`;
        out.push(s);
    }
    return out;
}

/**
 * Which slot a pointer at (dx, dy) from the ring's centre points at, for
 * a ring left open by a tap. `cur` is the slot lit now (-1 for none), so
 * the pick stays put near a border instead of flickering. Returns -1 in
 * the hub (clicking there closes the ring) and past the ring's edge
 * (clicking out there closes it too). Same maths as the landing page's
 * demo ring, with 0 straight up and going clockwise.
 */
export function pickSlot(dx, dy, cur = -1, scale = 1) {
    const dist = Math.hypot(dx, dy);
    const hub = RING.hub / 2 * scale;
    if (dist < (cur >= 0 ? hub - 6 * scale : hub))
        return -1;
    if (dist > ringReach(scale)[0] + RING.margin * 2 * scale)
        return -1;
    const a = (Math.atan2(dy, dx) * 180 / Math.PI + 90 + 360) % 360;
    if (cur >= 0 && cur < 8) {
        const off = Math.abs(((a - cur * 45) % 360 + 540) % 360 - 180);
        if (off <= 22.5 + 6)
            return cur;
    }
    return Math.floor(((a + 22.5) % 360) / 45);
}

/**
 * The slot an arrow key goes to: Up, Right, Down and Left light the slot
 * that way; Tab and Shift+Tab step round the ring. -1 for any other key.
 */
export function slotForKey(key, cur = -1) {
    switch (key) {
    case 'Up': return 0;
    case 'Right': return 2;
    case 'Down': return 4;
    case 'Left': return 6;
    case 'Tab': return cur < 0 ? 0 : (cur + 1) % 8;
    case 'BackTab': return cur < 0 ? 7 : (cur + 7) % 8;
    default: return -1;
    }
}

/** A slot index from the service, or -1 when it isn't one. */
export function slotIndex(n) {
    return Number.isInteger(n) && n >= 0 && n < 8 ? n : -1;
}

/**
 * The id to report for the focused window. The app's .desktop id is the
 * best name; otherwise the window's Wayland app id or X11 class.
 */
export function appIdFor({desktopId, sandboxedId, gtkAppId, wmClass}) {
    for (const v of [desktopId, sandboxedId, gtkAppId, wmClass]) {
        if (typeof v === 'string' && v.trim() !== '')
            return v.trim();
    }
    return '';
}

/** Whether the colour scheme asks for dark. */
export function prefersDark(colorScheme) {
    return colorScheme === 'prefer-dark';
}
