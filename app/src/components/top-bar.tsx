import { Icon, type IconName } from "@/components/icon";
import type { Theme } from "@/lib/theme";
import { close, minimize, toggleMaximize } from "@/lib/window";

function WinButton({ icon, label, onClick, danger }: { icon: IconName; label: string; onClick: () => void; danger?: boolean }) {
  return (
    <button
      type="button"
      aria-label={label}
      onClick={onClick}
      className={
        "inline-flex size-6 items-center justify-center rounded-full bg-ink/6 text-sub transition-colors duration-150 " +
        (danger ? "hover:bg-acc hover:text-white" : "hover:bg-ink/12 hover:text-ink")
      }
    >
      <Icon name={icon} className="size-3 stroke-[1.8]" />
    </button>
  );
}

/** The title bar: screen title on the left, theme and window buttons on the right. Drag it to move the window. */
export function TopBar({ title, subtitle, theme, onToggleTheme }: { title: string; subtitle: string; theme: Theme; onToggleTheme: () => void }) {
  return (
    <header className="flex h-14 flex-none items-center justify-between gap-4 pr-1 pl-4" data-tauri-drag-region>
      <div className="pointer-events-none min-w-0">
        <h1 className="truncate text-title font-semibold tracking-[-0.015em]">{title}</h1>
        <p className="mt-0.5 truncate text-small text-sub">{subtitle}</p>
      </div>
      <div className="flex flex-none items-center gap-2">
        <button
          type="button"
          aria-label={theme === "dark" ? "Use light mode" : "Use dark mode"}
          onClick={onToggleTheme}
          className="inline-flex size-8 items-center justify-center rounded-lg text-sub transition-colors duration-150 hover:bg-ink/6 hover:text-ink"
        >
          <Icon name={theme === "dark" ? "sun" : "moon"} />
        </button>
        <span className="mx-1 h-5 w-px bg-line/10" aria-hidden="true" />
        <WinButton icon="min" label="Minimize" onClick={() => void minimize()} />
        <WinButton icon="max" label="Maximize" onClick={() => void toggleMaximize()} />
        <WinButton icon="close" label="Close" onClick={() => void close()} danger />
      </div>
    </header>
  );
}
