import { Icon } from "@/components/icon";
import { SCREENS, type ScreenId } from "@/lib/screens";

/** Stands in for a screen that a later pull request adds. */
export function ComingNext({ id }: { id: ScreenId }) {
  const s = SCREENS[id];
  return (
    <div className="flex min-h-full animate-screen-in flex-col items-center justify-center gap-3 px-4 pt-1 pb-6 text-center">
      <span className="flex size-12 items-center justify-center rounded-xl bg-ink/5 text-faint">
        <Icon name={s.icon} className="size-6 stroke-[1.4]" />
      </span>
      <p className="text-label font-medium">{s.label}</p>
      <p className="max-w-80 text-small text-sub">This screen arrives in the next update.</p>
    </div>
  );
}
