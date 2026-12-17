// Writes every mouse drawing, light and dark, plain and with each control
// lit, as SVG files for a quick look: node scripts/mouse-preview.mts <dir>
import { mkdirSync, writeFileSync } from "node:fs";
import { genericMouse, mxMaster, type Slot, type Tone } from "../src/components/mouse/draw.ts";

const out = process.argv[2] ?? "mouse-preview";
mkdirSync(out, { recursive: true });
const drawings = {
  "mx-master-4": (o: Parameters<typeof genericMouse>[0]) => mxMaster(o, true),
  "mx-master-3": (o: Parameters<typeof genericMouse>[0]) => mxMaster(o, false),
  generic: genericMouse,
};
const lits: (Slot | null)[] = [null, "left", "middle", "thumb-wheel", "forward", "haptic-panel", "gesture"];
for (const [name, draw] of Object.entries(drawings))
  for (const tone of ["light", "dark"] as Tone[])
    for (const lit of lits) writeFileSync(`${out}/${name}-${tone}-${lit ?? "plain"}.svg`, draw({ tone, lit, id: "m" }));
