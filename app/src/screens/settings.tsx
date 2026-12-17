import { useCallback, useEffect, useRef, useState } from "react";
import { Icon, type IconName } from "@/components/icon";
import { Card, Row } from "@/components/section";
import { Segmented } from "@/components/segmented";
import { Sheet } from "@/components/sheet";
import { ErrorLine } from "@/components/side-panel";
import { Toast, useToast } from "@/components/toast";
import { Status, type Tone } from "@/components/status";
import { Toggle } from "@/components/toggle";
import { Button } from "@/components/ui/button";
import { backend, type Desktop, type LoginStart, type Prefs, type Snapshot } from "@/lib/backend";
import { stageOf } from "@/lib/release";
import type { ThemePref } from "@/lib/theme";
import { cn } from "@/lib/utils";

const THEMES: { value: ThemePref; label: string }[] = [
  { value: "system", label: "System" },
  { value: "light", label: "Light" },
  { value: "dark", label: "Dark" },
];

/** How to quit each app the service finds running beside it. HeyMouse never stops them itself. */
const QUIT: Record<string, string> = {
  Solaar: "pkill -f solaar",
  logiops: "sudo systemctl stop logid",
};

/** A row with an icon tile, as in the design's Desktop helpers card. */
function HelperRow({
  icon,
  title,
  detail,
  first,
  children,
}: {
  icon: IconName;
  title: string;
  detail: string;
  first?: boolean;
  children: React.ReactNode;
}) {
  return (
    <div className={cn("flex min-h-14 items-center justify-between gap-4 py-3", !first && "border-t border-line/6")}>
      <div className="flex min-w-0 items-center gap-3">
        <span className="flex size-8 flex-none items-center justify-center rounded-[10px] bg-ink/5 text-sub">
          <Icon name={icon} className="size-[18px]" />
        </span>
        <div className="min-w-0">
          <div className="text-label font-medium">{title}</div>
          <div className="mt-0.5 text-meta text-sub">{detail}</div>
        </div>
      </div>
      {children}
    </div>
  );
}

/** What the GNOME Shell extension row says, from the desktop and who reports the app in front. */
export function extensionStatus(
  d: Desktop,
  running: boolean,
): { tone: Tone; label: string; detail: string; canTurnOn?: boolean } {
  const gnome = d.gnome ? ` · GNOME ${d.gnome}` : "";
  if (d.focusSource === "gnome-shell") return { tone: "ok", label: "Connected", detail: `Tells HeyMouse the app in front${gnome}` };
  if (!d.gnome) {
    return d.focusSource === "x11"
      ? { tone: "plain", label: "Not needed", detail: "HeyMouse reads the app in front from X11 itself" }
      : { tone: "plain", label: "Only for GNOME", detail: "Other desktops can't tell HeyMouse the app in front yet" };
  }
  if (d.session === "x11") return { tone: "plain", label: "Not needed", detail: `On X11 HeyMouse reads the app in front itself${gnome}` };
  if (!running) return { tone: "plain", label: "Waiting", detail: "Start HeyMouse, and the extension connects" };
  if (d.extensionInstalled && d.extensionEnabled) {
    return { tone: "warn", label: "Log out once", detail: "It's turned on. Log out and back in to finish" };
  }
  if (d.extensionInstalled) {
    return { tone: "warn", label: "Turned off", detail: "It's off, so profiles can't follow the app in front", canTurnOn: true };
  }
  return { tone: "warn", label: "Not installed", detail: "Without it, profiles can't follow the app in front" };
}

/** "Solaar", "Solaar and logiops". */
function names(list: string[]): string {
  return list.length < 2 ? list.join("") : `${list.slice(0, -1).join(", ")} and ${list[list.length - 1]}`;
}

function ConflictCard({ conflicts }: { conflicts: string[] }) {
  const one = conflicts.length === 1;
  return (
    <section
      aria-label="Another mouse app is running"
      className="rounded-xl bg-card shadow-[0_0_0_1px_rgb(var(--acc)/0.35),0_1px_2px_rgb(var(--shadow-rgb)/0.04)]"
    >
      <div className="flex gap-3 px-5 pt-5 pb-5">
        <Icon name="warn" className="mt-0.5 size-[18px] flex-none text-acc" />
        <div className="min-w-0">
          <h2 className="text-ui font-semibold tracking-[-0.005em]">
            {names(conflicts)} {one ? "is" : "are"} also running
          </h2>
          <p className="mt-1 text-small text-sub">
            Two apps talking to one mouse fight over its buttons. Quit {one ? "it" : "them"} while you use HeyMouse.
            HeyMouse never stops other apps for you.
          </p>
          <div className="mt-3 flex flex-col gap-1.5">
            {conflicts.map((c) =>
              QUIT[c] ? (
                <div key={c} className="flex items-center gap-2 text-meta text-sub">
                  <span className="w-14 flex-none">{c}</span>
                  <code className="min-w-0 truncate rounded-md bg-ink/5 px-1.5 py-0.5 font-mono text-caption text-ink">
                    {QUIT[c]}
                  </code>
                </div>
              ) : null,
            )}
          </div>
        </div>
      </div>
    </section>
  );
}

function ReportSheet({ open, onOpenChange }: { open: boolean; onOpenChange: (open: boolean) => void }) {
  const [text, setText] = useState<string | null>(null);
  const [copied, setCopied] = useState(false);
  const pre = useRef<HTMLPreElement>(null);

  useEffect(() => {
    if (!open) return;
    setText(null);
    setCopied(false);
    let live = true;
    backend
      .deviceReport()
      .then((t) => live && setText(t))
      .catch(() => live && setText("HeyMouse couldn't put the report together."));
    return () => {
      live = false;
    };
  }, [open]);

  const copy = async () => {
    if (!text) return;
    try {
      await navigator.clipboard.writeText(text);
      setCopied(true);
    } catch {
      // No clipboard access: select the text so Ctrl+C copies it.
      const sel = window.getSelection();
      if (pre.current && sel) sel.selectAllChildren(pre.current);
    }
  };

  return (
    <Sheet
      open={open}
      onOpenChange={onOpenChange}
      title="Device report"
      description="What HeyMouse sees of your mouse and desktop, to paste into a bug report. It holds no names or files."
      footer={
        <div className="flex items-center justify-end gap-2">
          <Button variant="outline" size="sm" onClick={() => onOpenChange(false)}>
            Close
          </Button>
          <Button size="sm" disabled={!text} onClick={copy}>
            <Icon name={copied ? "check" : "file"} className="size-3.5" />
            {copied ? "Copied" : "Copy"}
          </Button>
        </div>
      }
    >
      <div className="px-5 pt-1 pb-4">
        <pre
          ref={pre}
          className="max-h-[248px] min-h-[120px] overflow-auto rounded-xl bg-ink/4 px-3.5 py-3 font-mono text-caption whitespace-pre text-ink select-text"
        >
          {text?.trimEnd() ?? "Reading…"}
        </pre>
      </div>
    </Sheet>
  );
}

/** How HeyMouse runs on this computer: login, top bar, theme, helpers, help. */
export function Settings({
  snapshot,
  themePref,
  onThemePref,
}: {
  snapshot: Snapshot;
  themePref: ThemePref;
  onThemePref: (p: ThemePref) => void;
}) {
  const [prefs, setPrefs] = useState<Prefs | null>(null);
  const [trayOk, setTrayOk] = useState(true);
  const [login, setLogin] = useState<LoginStart | null>(null);
  const [desktop, setDesktop] = useState<Desktop | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [report, setReport] = useState(false);
  const { toast, say } = useToast();

  const readDesktop = useCallback(() => {
    void backend.desktop().then(setDesktop, () => setDesktop(null));
  }, []);

  useEffect(() => {
    void backend.prefs().then(setPrefs, () => setPrefs({ tray: true }));
    void backend.trayAvailable().then(setTrayOk, () => setTrayOk(false));
    void backend.loginStart().then(setLogin, () => setLogin({ available: false, enabled: false }));
  }, []);

  // The extension may connect after the window opens, and the service may
  // start or stop: read the desktop again whenever the service changes.
  useEffect(readDesktop, [readDesktop, snapshot.running, snapshot.version]);
  useEffect(() => backend.onChanged(readDesktop), [readDesktop]);

  const setTray = async (on: boolean) => {
    setError(null);
    setPrefs({ tray: on });
    try {
      setPrefs(await backend.setTray(on));
      say(on ? "HeyMouse shows in the top bar" : "Top bar icon hidden");
    } catch (e) {
      setPrefs({ tray: !on });
      setError(String(e));
    }
  };

  const setLoginStart = async (on: boolean) => {
    if (!login) return;
    setError(null);
    setLogin({ ...login, enabled: on });
    try {
      setLogin(await backend.setLoginStart(on));
      say(on ? "HeyMouse starts when you log in" : "HeyMouse won't start at login");
    } catch (e) {
      setLogin(login);
      setError(String(e));
    }
  };

  const turnOnExtension = async () => {
    setError(null);
    try {
      await backend.enableExtension();
      say("GNOME Shell extension turned on");
      readDesktop();
      // A shell that already knows the extension starts it in a moment.
      window.setTimeout(readDesktop, 1500);
    } catch (e) {
      setError(String(e));
    }
  };

  const open = (which: "source" | "releases") => {
    setError(null);
    backend.openPage(which).catch((e) => setError(String(e)));
  };

  const ext = desktop ? extensionStatus(desktop, snapshot.running) : null;
  const version = snapshot.running && snapshot.version ? snapshot.version : null;

  const general = (
    <Card title="General">
      <Row
        first
        title="Start HeyMouse when I log in"
        detail={
          login && !login.available
            ? "Only with the installed package, not when run from source"
            : "Your mouse settings apply as soon as you're in"
        }
      >
        <Toggle
          label="Start HeyMouse when I log in"
          checked={!!login?.enabled}
          disabled={!login?.available}
          onChange={(on) => void setLoginStart(on)}
        />
      </Row>
      <Row
        title="Show in the top bar"
        detail={
          trayOk
            ? "Battery and the profile in use. Closing the window keeps HeyMouse there"
            : "Needs the AppIndicator library, which this computer doesn't have"
        }
      >
        <Toggle
          label="Show in the top bar"
          checked={trayOk && !!prefs?.tray}
          disabled={!trayOk || !prefs}
          onChange={(on) => void setTray(on)}
        />
      </Row>
      <Row title="Appearance">
        <Segmented label="Appearance" options={THEMES} value={themePref} onChange={onThemePref} />
      </Row>
    </Card>
  );

  const helpers = (
    <Card title="Desktop helpers" aside={<span className="text-meta text-faint">Tell HeyMouse which app is in front</span>}>
      <HelperRow first icon="shell" title="GNOME Shell extension" detail={ext?.detail ?? "Checking…"}>
        {ext?.canTurnOn ? (
          <Button variant="outline" size="sm" onClick={() => void turnOnExtension()}>
            Turn on
          </Button>
        ) : (
          ext && <Status tone={ext.tone}>{ext.label}</Status>
        )}
      </HelperRow>
      <HelperRow icon="globe" title="Browser add-on" detail="Profiles for sites like Figma and YouTube">
        <Status tone="plain">Coming later</Status>
      </HelperRow>
    </Card>
  );

  const updates = (
    <Card
      title="Updates"
      aside={
        <span className="text-meta text-faint tabular-nums">
          {version ? `HeyMouse ${version}${stageOf(version) ? ` ${stageOf(version).toLowerCase()}` : ""}` : "HeyMouse isn't running"}
        </span>
      }
    >
      <Row first title="What's new" detail="Each release lists new mice, features and fixes">
        <Button variant="outline" size="sm" onClick={() => open("releases")}>
          See releases
        </Button>
      </Row>
    </Card>
  );

  const help = (
    <Card title="Help">
      <Row first title="Device report" detail="What HeyMouse sees of your mouse, for a bug report">
        <Button variant="outline" size="sm" onClick={() => setReport(true)}>
          <Icon name="file" className="size-3.5" />
          Show
        </Button>
      </Row>
      <Row
        title="About HeyMouse"
        detail="Open source. Works with Logitech mice, and is not made by or affiliated with Logitech."
      >
        <Button variant="outline" size="sm" onClick={() => open("source")}>
          Source code
        </Button>
      </Row>
    </Card>
  );

  return (
    <div className="@container">
      <div className="flex flex-col gap-4 px-4 pt-1 pb-4">
        <ErrorLine error={error} />
        {/* A warning comes first: at the top when there's one column, on top of the right one otherwise. */}
        {snapshot.conflicts.length > 0 && (
          <div className="@min-[54rem]:hidden">
            <ConflictCard conflicts={snapshot.conflicts} />
          </div>
        )}
        <div className="grid grid-cols-1 items-start gap-4 @min-[54rem]:grid-cols-2">
          <div className="flex min-w-0 flex-col gap-4">
            {general}
            {helpers}
          </div>
          <div className="flex min-w-0 flex-col gap-4">
            {snapshot.conflicts.length > 0 && (
              <div className="hidden @min-[54rem]:block">
                <ConflictCard conflicts={snapshot.conflicts} />
              </div>
            )}
            {updates}
            {help}
          </div>
        </div>
      </div>
      <ReportSheet open={report} onOpenChange={setReport} />
      <Toast toast={toast} />
    </div>
  );
}
