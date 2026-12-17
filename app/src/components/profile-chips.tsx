import type { Settings } from "@/lib/backend";
import { ALL_APPS, profileIds, profileName } from "@/lib/bindings";
import { cn } from "@/lib/utils";

/** Monogram for a profile: its first letter, or a dot for All apps. */
function Mark({ id, name, on }: { id: string; name: string; on: boolean }) {
  return (
    <span
      className={cn(
        "flex size-5 flex-none items-center justify-center rounded-md text-micro font-semibold transition-colors duration-150",
        on ? "bg-ink text-[rgb(var(--base))]" : "bg-ink/7 text-sub",
      )}
      aria-hidden="true"
    >
      {id === ALL_APPS ? <span className="size-1.5 rounded-full bg-current" /> : name.slice(0, 1).toUpperCase()}
    </span>
  );
}

/**
 * Which profile the screen changes. The one in use now carries a dot, so
 * you can tell which one your mouse follows this moment.
 */
export function ProfileChips({
  settings,
  value,
  onChange,
}: {
  settings: Settings;
  value: string;
  onChange: (id: string) => void;
}) {
  return (
    <div
      role="radiogroup"
      aria-label="Profile to change"
      className="flex min-w-0 items-center gap-0.5 overflow-x-auto rounded-xl bg-ink/5 p-[3px] [scrollbar-width:none]"
    >
      {profileIds(settings).map((id) => {
        const on = id === value;
        const name = profileName(settings, id);
        return (
          <button
            key={id}
            type="button"
            role="radio"
            aria-checked={on}
            onClick={() => onChange(id)}
            className={cn(
              "flex h-[30px] flex-none items-center gap-2 rounded-[9px] pr-3 pl-[5px] text-small font-medium whitespace-nowrap transition-[background-color,color,box-shadow] duration-150",
              on ? "bg-card text-ink shadow-[0_0_0_1px_rgb(var(--line)/0.07),0_1px_3px_rgb(var(--shadow-rgb)/0.1)]" : "text-sub hover:text-ink",
            )}
          >
            <Mark id={id} name={name} on={on} />
            {name}
            {id === settings.activeProfile && (
              <span className="size-1.5 rounded-full bg-acc" title="In use now" aria-label="in use now" />
            )}
          </button>
        );
      })}
    </div>
  );
}
