import { cn } from "@/lib/utils";

/** A row of mutually exclusive choices, as in the app design's segmented control. */
export function Segmented<T extends string | number>({
  label,
  options,
  value,
  onChange,
  disabled,
  full,
}: {
  label: string;
  options: { value: T; label: string }[];
  value: T;
  onChange: (value: T) => void;
  disabled?: boolean;
  full?: boolean;
}) {
  const move = (e: React.KeyboardEvent, i: number) => {
    const step = { ArrowRight: 1, ArrowLeft: -1 }[e.key];
    if (!step) return;
    e.preventDefault();
    const next = (i + step + options.length) % options.length;
    onChange(options[next].value);
    (e.currentTarget.parentElement?.children[next] as HTMLElement | undefined)?.focus();
  };
  return (
    <div
      role="radiogroup"
      aria-label={label}
      className={cn("gap-0.5 rounded-[11px] bg-ink/5 p-[3px]", full ? "flex" : "inline-flex")}
    >
      {options.map((o, i) => {
        const on = o.value === value;
        return (
          <button
            key={String(o.value)}
            type="button"
            role="radio"
            aria-checked={on}
            tabIndex={on ? 0 : -1}
            disabled={disabled}
            onClick={() => onChange(o.value)}
            onKeyDown={(e) => move(e, i)}
            className={cn(
              "h-[26px] rounded-lg px-3 text-small font-medium whitespace-nowrap tabular-nums transition-[background-color,color,box-shadow] duration-150 disabled:opacity-60",
              full && "flex-1",
              on
                ? "bg-card text-ink shadow-[0_0_0_1px_rgb(var(--line)/0.07),0_1px_3px_rgb(var(--shadow-rgb)/0.1)]"
                : "text-sub hover:text-ink",
            )}
          >
            {o.label}
          </button>
        );
      })}
    </div>
  );
}
