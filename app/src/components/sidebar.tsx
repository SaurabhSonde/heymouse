import { Icon } from "@/components/icon";
import { Battery } from "@/components/battery";
import { LiveDot } from "@/components/live-dot";
import { MousePicture } from "@/components/mouse-picture";
import { modelFor } from "@/components/mouse/models";
import type { Device, Snapshot } from "@/lib/backend";
import { NAV, SCREENS, type ScreenId } from "@/lib/screens";
import { cn } from "@/lib/utils";
import { stageOf } from "@/lib/release";
import markLight from "@/assets/d-wave-mark-light.svg";
import markDark from "@/assets/d-wave-mark-dark.svg";

function Brand({ version }: { version: string }) {
  const stage = stageOf(version);
  return (
    <div className="flex h-10 items-center gap-2 pr-1 pl-2 text-ui font-semibold tracking-[-0.01em]" data-tauri-drag-region>
      <img src={markLight} alt="" className="pointer-events-none size-5 dark:hidden" />
      <img src={markDark} alt="" className="pointer-events-none hidden size-5 dark:block" />
      <span className="pointer-events-none">HeyMouse</span>
      {version && <span className="pointer-events-none font-mono text-[11px] font-medium tracking-normal text-faint">{version}</span>}
      {stage && (
        <span className="pointer-events-none rounded-full bg-acc/10 px-1.5 py-px font-mono text-[9.5px] font-medium tracking-[0.06em] text-acc-ink uppercase">
          {stage}
        </span>
      )}
    </div>
  );
}

function DeviceCard({ device, onOpen }: { device: Device | undefined; onOpen: () => void }) {
  return (
    <button
      type="button"
      onClick={onOpen}
      aria-label={device ? `${device.name}, open overview` : "No mouse connected"}
      className="mt-2 mb-1 flex w-full items-center gap-3 rounded-xl bg-card py-2 pr-3 pl-2 text-left transition-shadow duration-150 hover:shadow-hair"
    >
      <span className="relative flex size-11 flex-none items-center justify-center rounded-lg bg-ink/4 text-faint shadow-[inset_0_0_0_1px_rgb(var(--ink)/0.08)]">
        {device ? <MousePicture model={modelFor(device)} className="size-9" /> : <Icon name="mouse" />}
        {device && <LiveDot className="absolute -right-0.5 -bottom-0.5 shadow-[0_0_0_2px_rgb(var(--card))]" />}
      </span>
      <span className="min-w-0 flex-1">
        <span className="block truncate text-ui leading-[1.25] font-semibold tracking-[-0.01em]">
          {device ? device.name : "No mouse"}
        </span>
        <span className="mt-1 flex items-center gap-1.5 text-meta text-sub">
          {device ? (
            <>
              {device.battery !== null && (
                <>
                  <Battery percent={device.battery} />
                  <span className="tabular-nums">{device.battery}%</span>
                  <span aria-hidden="true">·</span>
                </>
              )}
              <span className="truncate">{device.connection}</span>
            </>
          ) : (
            "Not connected"
          )}
        </span>
      </span>
    </button>
  );
}

function NavItem({ id, active, onSelect }: { id: ScreenId; active: boolean; onSelect: (id: ScreenId) => void }) {
  const s = SCREENS[id];
  return (
    <button
      type="button"
      onClick={() => onSelect(id)}
      aria-current={active ? "page" : undefined}
      className={cn(
        "flex h-9 w-full items-center gap-3 rounded-lg pr-2 pl-3 text-label font-medium transition-[background-color,color,box-shadow] duration-150 [&+&]:mt-0.5",
        active ? "bg-card text-ink shadow-raised" : "text-sub hover:bg-ink/4.5 hover:text-ink",
      )}
    >
      <Icon name={s.icon} className={active ? "text-acc-ink" : undefined} />
      <span>{s.label}</span>
    </button>
  );
}

export function Sidebar({
  snapshot,
  screen,
  onSelect,
}: {
  snapshot: Snapshot;
  screen: ScreenId;
  onSelect: (id: ScreenId) => void;
}) {
  const device = snapshot.devices[0];
  return (
    <aside
      aria-label="HeyMouse"
      className="flex w-62 flex-none flex-col overflow-auto rounded-xl bg-canvas p-2 dark:shadow-[inset_0_0_0_1px_rgb(var(--line)/0.05)]"
    >
      <Brand version={snapshot.version} />
      <DeviceCard device={device} onOpen={() => onSelect("overview")} />
      {NAV.map((group) => (
        <nav key={group.label} aria-label={group.label}>
          <div className="px-3 pt-4 pb-2 text-meta leading-4 font-medium text-faint">{group.label}</div>
          {group.items.map((id) => (
            <NavItem key={id} id={id} active={screen === id} onSelect={onSelect} />
          ))}
        </nav>
      ))}
      <div className="mt-auto pt-4">
        <div className="rounded-xl bg-card shadow-[0_0_0_1px_rgb(var(--line)/0.06)]">
          <div className={cn("flex min-h-10 items-center gap-2 px-3 text-small", !snapshot.running && "text-faint")}>
            <LiveDot on={snapshot.running} />
            <span className="truncate text-sub">
              {snapshot.running ? `Using ${snapshot.activeProfile || "All apps"}` : "HeyMouse service is off"}
            </span>
          </div>
        </div>
      </div>
    </aside>
  );
}
