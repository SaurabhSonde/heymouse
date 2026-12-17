import { useEffect, useRef, useState } from "react";
import { Sidebar } from "@/components/sidebar";
import { TopBar } from "@/components/top-bar";
import { WindowFrame } from "@/components/window-frame";
import { TooltipProvider } from "@/components/ui/tooltip";
import { backend, type Snapshot } from "@/lib/backend";
import { SCREENS, type Focus, type ScreenId } from "@/lib/screens";
import { useService } from "@/lib/use-service";
import { useTheme } from "@/lib/theme";
import { show } from "@/lib/window";
import { onPreviewMessage, preview, tellPage } from "@/lib/preview";
import { NoMouse } from "@/screens/no-mouse";
import { Buttons } from "@/screens/buttons";
import { Ring } from "@/screens/ring";
import { Scroll } from "@/screens/scroll";
import { Haptics } from "@/screens/haptics";
import { Apps } from "@/screens/apps";
import { Overview } from "@/screens/overview";
import { Settings } from "@/screens/settings";
import { Sync } from "@/screens/sync";

const EMPTY: Snapshot = { running: false, version: "", devices: [], conflicts: [], activeProfile: "" };

export default function App() {
  const { state, refresh, edit } = useService();
  const { theme, pref, setPref, toggle } = useTheme();
  const [screen, setScreen] = useState<ScreenId>(preview.screen ?? "overview");
  // What a link from another screen asked to open on arrival, such as the
  // button that opens the ring. The sidebar clears it.
  const [focus, setFocus] = useState<Focus>({});
  const go = (id: ScreenId, f: Focus = {}) => {
    setFocus(f);
    setScreen(id);
  };

  // In the landing page's preview (never inside the app), the page picks
  // the screen and hears which one is showing.
  useEffect(
    () =>
      onPreviewMessage((m) => {
        if (m.screen) {
          setFocus({});
          setScreen(m.screen);
        }
      }),
    [],
  );
  const told = useRef(false);
  useEffect(() => {
    tellPage({ screen, ready: !told.current });
    told.current = true;
  }, [screen]);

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
        <Sidebar snapshot={snapshot} screen={screen} onSelect={(id) => go(id)} />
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
                onCheckAgain={() => backend.startService().then(refresh, refresh)}
              />
            ) : screen === "overview" ? (
              <Overview
                key={snapshot.devices[0].id}
                device={snapshot.devices[0]}
                summary={state.status === "ready" ? state.summary : null}
                activeProfile={snapshot.activeProfile}
                onNavigate={go}
              />
            ) : screen === "buttons" ? (
              <Buttons
                key={snapshot.devices[0].id}
                device={snapshot.devices[0]}
                focus={focus}
                settings={state.status === "ready" ? state.settings : null}
                onEdit={edit}
                onNavigate={go}
              />
            ) : screen === "ring" ? (
              <Ring
                key={snapshot.devices[0].id}
                device={snapshot.devices[0]}
                settings={state.status === "ready" ? state.settings : null}
                onEdit={edit}
                focus={focus}
                onNavigate={go}
              />
            ) : screen === "scroll" ? (
              <Scroll
                key={snapshot.devices[0].id}
                device={snapshot.devices[0]}
                settings={state.status === "ready" ? state.settings : null}
                onEdit={edit}
                onNavigate={go}
              />
            ) : screen === "haptics" ? (
              <Haptics
                key={snapshot.devices[0].id}
                device={snapshot.devices[0]}
                settings={state.status === "ready" ? state.settings : null}
                onEdit={edit}
              />
            ) : screen === "apps" ? (
              <Apps
                settings={state.status === "ready" ? state.settings : null}
                onEdit={edit}
                onNavigate={go}
              />
            ) : screen === "settings" ? (
              <Settings snapshot={snapshot} themePref={pref} onThemePref={setPref} />
            ) : (
              <Sync />
            )}
          </div>
        </main>
      </WindowFrame>
    </TooltipProvider>
  );
}
