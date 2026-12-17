// shadcn's Switch, sized and coloured as in the app design: 36 x 22, orange
// when on. The component file itself stays as shadcn wrote it.
import { Switch } from "@/components/ui/switch";

export function Toggle({
  checked,
  onChange,
  label,
  disabled,
}: {
  checked: boolean;
  onChange: (on: boolean) => void;
  label: string;
  disabled?: boolean;
}) {
  return (
    <Switch
      aria-label={label}
      checked={checked}
      disabled={disabled}
      onCheckedChange={(on) => onChange(on)}
      className="hm-toggle px-[2px] data-[size=default]:h-[22px] data-[size=default]:w-9 data-checked:bg-acc data-unchecked:bg-ink/14 dark:data-unchecked:bg-ink/14 focus-visible:ring-acc/40 focus-visible:ring-[3px]"
    />
  );
}
