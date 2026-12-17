import { useEffect, useState } from "react";
import { Sidebar } from "@/components/sidebar";
import { TopBar } from "@/components/top-bar";
import { WindowFrame } from "@/components/window-frame";
import { TooltipProvider } from "@/components/ui/tooltip";
import type { Snapshot } from "@/lib/backend";
import { SCREENS, type ScreenId } from "@/lib/screens";
import { useService } from "@/lib/use-service";
import { useTheme } from "@/lib/theme";
import { show } from "@/lib/window";
import { ComingNext } from "@/screens/coming-next";
import { NoMouse } from "@/screens/no-mouse";
import { Buttons } from "@/screens/buttons";
import { Overview } from "@/screens/overview";

const EMPTY: Snapshot = { running: false, version: "", devices: [], conflicts: [], activeProfile: "" };

export default function App() {
  const { state, refresh, edit } = useService();
  const { theme, toggle } = useTheme();
  const [screen, setScreen] = useState<ScreenId>("overview");

  // The window starts hidden and appears once the first read is drawn, so
  // it never shows a half-built frame. No requestAnimationFrame here: a hidden
  // WebKitGTK window never paints, so the callback would never run.
  const ready = state.status !== "loading";
  useEffect(() => {
    if (ready) void show();
  }, [ready]);

  if (!ready) return null;

  const snapshot = state.status === "ready" ? state.snapshot : EMPTY;
  const info = SCREENS[screen];
  const noMouse = info.needsMouse && snapshot.devices.length === 0;

  return (
    <TooltipProvider>
      <WindowFrame>
        <Sidebar snapshot={snapshot} screen={screen} onSelect={setScreen} />
        <main className="flex min-w-0 flex-1 flex-col pl-2">
          <TopBar
            title={info.title}
            subtitle={noMouse ? "No mouse connected" : info.subtitle}
            theme={theme}
            onToggleTheme={toggle}
          />
          {/* Screens swap in place with no entry motion: a slide made the content
              overflow for a moment and flashed a scroll bar on every switch. */}
          <div className="min-h-0 flex-1 overflow-x-hidden overflow-y-auto">
            {noMouse ? (
              <NoMouse
                key="no-mouse"
                running={snapshot.running}
                checks={state.status === "ready" ? state.checks : null}
                onCheckAgain={refresh}
              />
            ) : screen === "overview" ? (
              <Overview
                key={snapshot.devices[0].id}
                device={snapshot.devices[0]}
                summary={state.status === "ready" ? state.summary : null}
                activeProfile={snapshot.activeProfile}
                onNavigate={setScreen}
              />
            ) : screen === "buttons" ? (
              <Buttons
                key={snapshot.devices[0].id}
                device={snapshot.devices[0]}
                settings={state.status === "ready" ? state.settings : null}
                onEdit={edit}
                onNavigate={setScreen}
              />
            ) : (
              <ComingNext key={screen} id={screen} />
            )}
          </div>
        </main>
      </WindowFrame>
    </TooltipProvider>
  );
}
