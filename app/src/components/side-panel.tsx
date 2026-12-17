// The panel beside a screen's picture: what the picked thing does now, which
// profile that comes from, a way back to the default, and the action list.
// Buttons and Action ring both use it, so the two look and behave the same.
import { useState } from "react";
import { Icon, type IconName } from "@/components/icon";
import type { Edit, Settings } from "@/lib/backend";
import { ALL_APPS, isChanged, label, profileName, type Kind } from "@/lib/bindings";
import { cn } from "@/lib/utils";

export function SidePanel({ label: aria, children }: { label: string; children: React.ReactNode }) {
  return (
    <aside
      aria-label={aria}
      className="flex max-h-[34rem] min-h-0 flex-1 flex-col overflow-hidden rounded-xl bg-card @min-[54rem]:max-h-none shadow-[0_0_0_1px_rgb(var(--line)/0.07),0_1px_2px_rgb(var(--shadow-rgb)/0.04),0_12px_32px_-18px_rgb(var(--shadow-rgb)/0.25)]"
    >
      {children}
    </aside>
  );
}

/** "For all apps", "For VS Code only" or "Same as All apps". */
export function scopeText(settings: Settings, profile: string, kind: Kind, slot: string): string {
  const name = profileName(settings, profile);
  if (profile === ALL_APPS) return "For all apps";
  if (isChanged(settings, profile, kind, slot)) return `For ${name} only`;
  const parent = settings.config.profiles[profile]?.parent ?? ALL_APPS;
  return `Same as ${profileName(settings, parent)}`;
}

export function PanelHead({
  badge,
  eyebrow,
  title,
  scope,
}: {
  badge: React.ReactNode;
  eyebrow: string;
  title: string;
  /** The scope row: which profile this comes from, and a reset. */
  scope?: React.ReactNode;
}) {
  return (
    <div className="flex-none px-4 pt-4 pb-3">
      <div className="flex items-center gap-3">
        <span className="flex size-8 flex-none items-center justify-center rounded-[10px] bg-ink font-mono text-meta font-semibold text-[rgb(var(--base))]">
          {badge}
        </span>
        <div className="min-w-0">
          <div className="truncate text-caption font-medium text-faint">{eyebrow}</div>
          <div className="truncate text-heading font-semibold tracking-[-0.01em]">{title}</div>
        </div>
      </div>
      {scope}
    </div>
  );
}

/** Which profile the setting comes from, and a way back when it was changed. */
export function ScopeRow({
  settings,
  profile,
  kind,
  slot,
  back,
  busy,
  onReset,
}: {
  settings: Settings;
  profile: string;
  kind: Kind;
  slot: string;
  /** What the slot goes back to. */
  back: string | null;
  busy: boolean;
  onReset: () => void;
}) {
  const changed = isChanged(settings, profile, kind, slot);
  return (
    <div className="mt-3 flex min-h-7 items-center justify-between gap-2">
      <span className="inline-flex h-6 min-w-0 items-center gap-1.5 rounded-full bg-ink/5.5 px-2.5 text-caption font-medium text-sub">
        <span className={cn("size-1.5 flex-none rounded-full", changed ? "bg-acc" : "bg-ink/30")} />
        <span className="truncate">{scopeText(settings, profile, kind, slot)}</span>
      </span>
      {changed && (
        <button
          type="button"
          disabled={busy}
          onClick={onReset}
          title={`Go back to ${label(settings, back)}`}
          className="inline-flex h-7 flex-none items-center gap-1.5 rounded-lg px-2 text-small text-sub transition-colors hover:bg-ink/5 hover:text-ink"
        >
          <Icon name="reset" className="size-3.5" />
          {profile === ALL_APPS
            ? "Use default"
            : `Use ${profileName(settings, settings.config.profiles[profile]?.parent ?? ALL_APPS)}`}
        </button>
      )}
    </div>
  );
}

export function Note({ icon = "info", children }: { icon?: IconName; children: React.ReactNode }) {
  return (
    <div className="flex gap-3 rounded-xl bg-ink/4 px-3.5 py-3 text-small text-sub">
      <Icon name={icon} className="mt-px size-4 flex-none" />
      <div>{children}</div>
    </div>
  );
}

export function ErrorLine({ error }: { error: string | null }) {
  if (!error) return null;
  return (
    <p role="alert" className="mx-4 mb-2 flex-none rounded-lg bg-acc/8 px-3 py-2 text-small text-acc-ink">
      {error}
    </p>
  );
}

/** Runs one edit at a time and keeps its error to show. */
export function useEditRunner(onEdit: (e: Edit) => Promise<void>) {
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  /** Resolves true once the change went through. */
  const run = async (e: Edit): Promise<boolean> => {
    setBusy(true);
    setError(null);
    try {
      await onEdit(e);
      return true;
    } catch (err) {
      setError(String(err));
      return false;
    } finally {
      setBusy(false);
    }
  };
  return { busy, error, setError, run };
}
