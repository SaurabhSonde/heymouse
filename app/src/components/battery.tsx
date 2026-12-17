/** A small battery drawing, 20 by 10, filled to the level. */
export function Battery({ percent }: { percent: number }) {
  const fill = Math.max(1, Math.round((Math.min(100, Math.max(0, percent)) / 100) * 16));
  return (
    <span
      className="relative h-2.5 w-5 flex-none rounded-[3px] shadow-[inset_0_0_0_1.2px_rgb(var(--ink)/0.45)] after:absolute after:top-[3px] after:-right-[3px] after:h-1 after:w-[1.5px] after:rounded-[1px] after:bg-ink/45"
      aria-hidden="true"
    >
      <i className="absolute top-0.5 bottom-0.5 left-0.5 rounded-[1.5px] bg-ink/85" style={{ width: fill }} />
    </span>
  );
}
