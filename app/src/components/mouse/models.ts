// Which drawing to show for the connected mouse, and where its controls sit
// on that drawing. A model HeyMouse has no drawing of yet gets the plain
// mouse, with only the controls every mouse has, so the picture never shows
// a button the mouse in your hand doesn't have.
import { GENERIC_VIEWBOX, MX4_VIEWBOX, MX_VIEWBOX, genericMouse, mxMaster, mxMaster4, type DrawOptions, type Slot } from "./draw";

/** A control you can change, as the Buttons screen lists it. */
export type Control = {
  slot: Slot;
  /** Where its number sits, in the drawing's own units. */
  x: number;
  y: number;
};

export type Model = {
  key: "mx-master-4" | "mx-master-3" | "generic";
  viewBox: string;
  draw: (o: DrawOptions) => string;
  /** The changeable controls, in the order they are numbered. */
  controls: Control[];
  /** Where left click sits. It can't be changed, so it has no number. */
  left: { x: number; y: number };
  haptic: boolean;
  /** Where the Buttons screen would like a label, if not where it usually goes. */
  labelY?: Partial<Record<Slot, number>>;
};

/** Names for people, as the Overview and the Buttons screen show them. */
export const SLOT_NAMES: Record<Slot, string> = {
  left: "Left click",
  right: "Right button",
  middle: "Wheel click",
  "mode-shift": "Mode shift",
  "thumb-wheel": "Thumb wheel",
  forward: "Forward",
  back: "Back",
  "haptic-panel": "Haptic panel",
  gesture: "Gesture button",
};

// The control ids the service reports in ButtonPressed
// (crates/heymoused/src/buttons.rs and pointer.rs). The two 0xF0xx ids
// aren't HID++ controls: they mean a wheel is turning.
export const LEFT_CLICK = 0x0050;
export const WHEEL_TURN = 0xf001;
export const THUMB_WHEEL_TURN = 0xf002;

/** Controls that only light up: a left click or a wheel turn isn't a button to pick or remap. */
export const LIGHT_ONLY: ReadonlySet<number> = new Set([LEFT_CLICK, WHEEL_TURN, THUMB_WHEEL_TURN]);
export const CONTROL_SLOTS: Record<number, Slot> = {
  [LEFT_CLICK]: "left",
  [WHEEL_TURN]: "middle",
  [THUMB_WHEEL_TURN]: "thumb-wheel",
  0x0051: "right",
  0x0052: "middle",
  0x0053: "back",
  0x0056: "forward",
  0x00c3: "gesture",
  0x00c4: "mode-shift",
  0x01a0: "haptic-panel",
};

// Numbers sit on the control, nudged clear of a neighbour where two are close.
const MX_TOP: Control[] = [
  { slot: "right", x: 298, y: 150 },
  { slot: "middle", x: 238, y: 122 },
  { slot: "mode-shift", x: 238, y: 201 },
  { slot: "thumb-wheel", x: 119, y: 242 },
  { slot: "forward", x: 94, y: 290 },
  { slot: "back", x: 74, y: 334 },
];

const MODELS: Record<Model["key"], Model> = {
  "mx-master-4": {
    key: "mx-master-4",
    viewBox: MX4_VIEWBOX,
    draw: mxMaster4,
    // Numbered top first, then down the thumb side from front to back, the
    // way the Buttons screen lists them. The haptic panel's number sits in
    // its ring of dots (RING_MARK in draw.ts), below the gesture button.
    controls: [
      { slot: "right", x: 340, y: 166 },
      { slot: "middle", x: 265, y: 142 },
      { slot: "mode-shift", x: 265, y: 240 },
      { slot: "gesture", x: 120, y: 224 },
      { slot: "thumb-wheel", x: 164, y: 262 },
      { slot: "forward", x: 122, y: 284 },
      { slot: "back", x: 130, y: 330 },
      { slot: "haptic-panel", x: 82, y: 292 },
    ],
    left: { x: 206, y: 128 },
    haptic: true,
    // Down the left in the order the controls sit, front to back, so no two
    // leader lines cross: gesture is ahead of the thumb wheel here.
    labelY: { gesture: 0.3, "thumb-wheel": 0.43, forward: 0.56, "haptic-panel": 0.69, back: 0.83 },
  },
  "mx-master-3": {
    key: "mx-master-3",
    viewBox: MX_VIEWBOX,
    draw: mxMaster,
    controls: [...MX_TOP, { slot: "gesture", x: 74, y: 426 }],
    left: { x: 172, y: 140 },
    haptic: false,
  },
  generic: {
    key: "generic",
    viewBox: GENERIC_VIEWBOX,
    draw: genericMouse,
    controls: [
      { slot: "right", x: 244, y: 140 },
      { slot: "middle", x: 180, y: 126 },
    ],
    left: { x: 116, y: 140 },
    haptic: false,
  },
};

/**
 * The drawing for a mouse, from the name and id the service reports. The id
 * ends in the model's product id (b042 is the MX Master 4 on Bluetooth).
 */
export function modelFor(device: { id: string; name: string }): Model {
  const name = device.name.toLowerCase();
  const pid = device.id.toLowerCase().split("-").pop() ?? "";
  if (/mx master 4/.test(name) || pid === "b042") return MODELS["mx-master-4"];
  if (/mx master 3/.test(name)) return MODELS["mx-master-3"];
  return MODELS.generic;
}

/** Turns a point in the drawing's units into a percentage of its box. */
export function place(model: Model, c: Control): { left: string; top: string } {
  const [vx, vy, vw, vh] = model.viewBox.split(" ").map(Number);
  return { left: `${((c.x - vx) / vw) * 100}%`, top: `${((c.y - vy) / vh) * 100}%` };
}

/** The drawing's box: x, y, width and height in its own units. */
export function box(model: Model): [number, number, number, number] {
  const [vx, vy, vw, vh] = model.viewBox.split(" ").map(Number);
  return [vx, vy, vw, vh];
}

export function aspect(model: Model): string {
  const [, , vw, vh] = model.viewBox.split(" ").map(Number);
  return `${vw} / ${vh}`;
}
