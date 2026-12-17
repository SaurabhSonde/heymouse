// shadcn's Select, sized as the app design's small grey select. The
// component file itself stays as shadcn wrote it.
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select";
import type { HapticPattern } from "@/lib/backend";
import { PATTERNS } from "@/lib/haptics";

const ITEMS = PATTERNS.map((p) => ({ value: p.id, label: p.name }));

export function PatternSelect({
  value,
  onChange,
  label,
  disabled,
}: {
  value: HapticPattern;
  onChange: (p: HapticPattern) => void;
  label: string;
  disabled?: boolean;
}) {
  return (
    <Select
      items={ITEMS}
      value={value}
      disabled={disabled}
      onValueChange={(v) => {
        if (v) onChange(v as HapticPattern);
      }}
    >
      <SelectTrigger
        aria-label={label}
        size="sm"
        className="w-[124px] rounded-[10px] border-0 bg-ink/5 pr-2.5 pl-3 text-small font-medium text-ink hover:bg-ink/8 data-[size=sm]:h-8 dark:bg-ink/5 dark:hover:bg-ink/8 focus-visible:ring-[3px] focus-visible:ring-acc/40 [&_svg]:text-sub"
      >
        <SelectValue />
      </SelectTrigger>
      <SelectContent className="min-w-36 rounded-xl p-1">
        {ITEMS.map((i) => (
          <SelectItem key={i.value} value={i.value} className="rounded-lg py-1.5 text-small">
            {i.label}
          </SelectItem>
        ))}
      </SelectContent>
    </Select>
  );
}
