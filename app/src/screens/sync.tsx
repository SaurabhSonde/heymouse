import { useEffect, useState } from "react";
import { Icon } from "@/components/icon";
import { Card, Row } from "@/components/section";
import { Segmented } from "@/components/segmented";
import { Status } from "@/components/status";
import { Toggle } from "@/components/toggle";
import { Button } from "@/components/ui/button";
import { backend, type Desktop } from "@/lib/backend";
import { cn } from "@/lib/utils";

// Sync is only a screen for now: nothing leaves this computer. The choices
// below are kept on this computer, ready for when sync arrives. The other
// states (copying, behind, up to date) are drawn from made-up computers,
// and the real app only shows them when a debug build is asked to.

type What = "buttons" | "ring" | "apps" | "haptics" | "pointer";
type Method = "account" | "folder";
type Choices = { what: Record<What, boolean>; method: Method };

const WHAT: { id: What; title: string; detail?: [on: string, off: string] }[] = [
  { id: "buttons", title: "Buttons and gestures" },
  { id: "ring", title: "Action ring" },
  { id: "apps", title: "App profiles" },
  { id: "haptics", title: "Haptics" },
  {
    id: "pointer",
    title: "Pointer and scroll speed",
    detail: ["Every computer gets the same speed", "Off, so each computer keeps a speed that suits its screen"],
  },
];

const METHODS: { value: Method; label: string }[] = [
  { value: "account", label: "HeyMouse account" },
  { value: "folder", label: "A synced folder" },
];

const DEFAULTS: Choices = {
  what: { buttons: true, ring: true, apps: true, haptics: true, pointer: false },
  method: "account",
};

const KEY = "heymouse.sync";

function readChoices(): Choices {
  try {
    const saved = JSON.parse(localStorage.getItem(KEY) ?? "null") as Partial<Choices> | null;
    if (!saved) return DEFAULTS;
    return {
      what: { ...DEFAULTS.what, ...saved.what },
      method: saved.method === "folder" ? "folder" : "account",
    };
  } catch {
    return DEFAULTS;
  }
}

type Computer = { name: string; meta: string; kind: "laptop" | "desk"; me?: boolean };

/** Where sync stands. Only "off" is real today. */
export type SyncState =
  | { kind: "off" }
  | { kind: "behind"; behind: string; changes: number }
  | { kind: "copying"; progress: number[] }
  | { kind: "upToDate" };

/** The made-up computers beside this one, for the preview states. */
const OTHERS: Computer[] = [
  { name: "Home desktop", meta: "Fedora · KDE Plasma", kind: "desk" },
  { name: "Studio laptop", meta: "Arch · Hyprland", kind: "laptop" },
];

/** A preview name from a debug build or the browser preview, as a state. */
export function previewState(name: string): SyncState {
  switch (name) {
    case "behind":
      return { kind: "behind", behind: "Home desktop", changes: 2 };
    case "copying":
      return { kind: "copying", progress: [100, 64, 0] };
    case "uptodate":
      return { kind: "upToDate" };
    default:
      return { kind: "off" };
  }
}

/** "Ubuntu 24.04.1 LTS" → "Ubuntu 24.04"; the desktop and session after it. */
function thisComputer(d: Desktop | null): Computer {
  const os = (d?.os ?? "").replace(/\s+LTS$/, "").replace(/^(.*?\d+\.\d+)\.\d+/, "$1");
  const parts = [os || "Linux", d?.gnome ? "GNOME" : "", d?.session === "x11" ? "X11" : d?.session ? "Wayland" : ""];
  return { name: "This computer", meta: parts.filter(Boolean).join(" · "), kind: "laptop", me: true };
}

function ComputerRow({
  c,
  state,
  progress,
  first,
}: {
  c: Computer;
  state: "done" | "waiting" | "busy" | "none";
  progress?: number;
  first?: boolean;
}) {
  return (
    <div className={cn("flex min-h-16 items-center gap-3 px-5 py-3", !first && "border-t border-line/6")}>
      <span className="flex size-9 flex-none items-center justify-center rounded-[10px] bg-ink/5 text-sub">
        <Icon name={c.kind} className="size-[18px]" />
      </span>
      <div className="min-w-0 flex-1">
        <div className="text-label font-medium">{c.name}</div>
        <div className="mt-0.5 truncate text-meta text-sub">{c.meta}</div>
        {state === "busy" && (
          <div className="mt-2 h-1 overflow-hidden rounded-full bg-ink/8" aria-hidden="true">
            <i className="block h-full rounded-full bg-acc transition-[width] duration-300" style={{ width: `${progress}%` }} />
          </div>
        )}
      </div>
      {state === "busy" && <span className="w-9 flex-none text-right text-meta text-sub tabular-nums">{progress}%</span>}
      {state === "waiting" && <Status tone="warn">2 changes waiting</Status>}
      {state === "done" && (
        <Status tone="plain">
          <Icon name="check" className="size-3" />
          Up to date
        </Status>
      )}
    </div>
  );
}

function OtherComputersHint() {
  return (
    <div className="flex min-h-16 items-center gap-3 border-t border-line/6 px-5 py-3">
      <span className="flex size-9 flex-none items-center justify-center rounded-[10px] border border-dashed border-line/16 text-faint">
        <Icon name="desk" className="size-[18px]" />
      </span>
      <div className="min-w-0">
        <div className="text-label font-medium text-sub">Your other computers</div>
        <div className="mt-0.5 text-meta text-faint">They show up here once sync is on</div>
      </div>
    </div>
  );
}

function Overview({ state, me, onCopy }: { state: SyncState; me: Computer; onCopy: () => void }) {
  const head = {
    off: "Sync is on its way",
    behind: state.kind === "behind" ? `${state.behind} is ${state.changes} changes behind` : "",
    copying:
      state.kind === "copying"
        ? `Copying your setup · ${state.progress.filter((p) => p >= 100).length} of ${state.progress.length}`
        : "",
    upToDate: "Up to date on 3 computers",
  }[state.kind];
  const sub = {
    off: "For now your setup stays on this computer. Pick what you'd like copied, and it's ready when sync arrives.",
    behind: "Last copied yesterday from this computer",
    copying: "Keep HeyMouse open on the other computers",
    upToDate: "Copied just now from this computer",
  }[state.kind];

  return (
    <section aria-label="Your computers" className="rounded-xl bg-card shadow-card">
      <div className="flex items-start justify-between gap-4 px-5 pt-5 pb-4">
        <div className="min-w-0">
          <h2 className="text-[18px] leading-6 font-semibold tracking-[-0.01em]">{head}</h2>
          <p className="mt-1 max-w-[42ch] text-small text-sub">{sub}</p>
        </div>
        {state.kind === "off" && <Status tone="plain">Coming soon</Status>}
      </div>
      {state.kind !== "off" && (
        <div className="px-5 pb-5">
          <Button disabled={state.kind === "copying"} onClick={onCopy}>
            <Icon name="sync" className="size-3.5" />
            {state.kind === "copying" ? "Copying…" : "Copy my setup to all computers"}
          </Button>
        </div>
      )}
      <div className="border-t border-line/6 pb-1">
        {state.kind === "off" ? (
          <>
            <ComputerRow first c={me} state="none" />
            <OtherComputersHint />
          </>
        ) : (
          [me, ...OTHERS].map((c, i) => {
            const progress = state.kind === "copying" ? state.progress[i] : 100;
            const rowState =
              state.kind === "copying" && progress < 100
                ? "busy"
                : state.kind === "behind" && c.name === state.behind
                  ? "waiting"
                  : "done";
            return <ComputerRow key={c.name} first={i === 0} c={c} state={rowState} progress={progress} />;
          })
        )}
      </div>
    </section>
  );
}

/** The Sync screen. Nothing here talks to a server or the network. */
export function Sync() {
  const [choices, setChoices] = useState<Choices>(readChoices);
  const [desktop, setDesktop] = useState<Desktop | null>(null);
  const [state, setState] = useState<SyncState>({ kind: "off" });

  useEffect(() => {
    void backend.desktop().then(setDesktop, () => setDesktop(null));
    void backend.syncPreview().then((p) => setState(previewState(p)), () => undefined);
  }, []);

  const save = (next: Choices) => {
    setChoices(next);
    try {
      localStorage.setItem(KEY, JSON.stringify(next));
    } catch {
      // Storage full or off: the choice still holds until the app closes.
    }
  };

  // Only the made-up preview states have something to copy.
  const copy = () => setState({ kind: "copying", progress: [100, 64, 0] });

  return (
    <div className="@container">
      <div className="grid grid-cols-1 items-start gap-4 px-4 pt-1 pb-4 @min-[54rem]:grid-cols-[minmax(0,1.25fr)_minmax(0,1fr)]">
        <Overview state={state} me={thisComputer(desktop)} onCopy={copy} />
        <div className="flex min-w-0 flex-col gap-4">
          <Card title="What gets copied">
            {WHAT.map((w, i) => (
              <Row key={w.id} first={i === 0} title={w.title} detail={w.detail?.[choices.what[w.id] ? 0 : 1]}>
                <Toggle
                  label={w.title}
                  checked={choices.what[w.id]}
                  onChange={(on) => save({ ...choices, what: { ...choices.what, [w.id]: on } })}
                />
              </Row>
            ))}
          </Card>
          <Card title="How it syncs">
            <div className="pt-2 pb-3">
              <Segmented
                full
                label="How it syncs"
                options={METHODS}
                value={choices.method}
                onChange={(method) => save({ ...choices, method })}
              />
              <div className="mt-3 flex gap-2.5 rounded-[10px] bg-ink/4 px-3 py-2.5 text-meta text-sub">
                <Icon name={choices.method === "account" ? "cloud" : "folder"} className="mt-px size-4 flex-none" />
                <span>
                  {choices.method === "account"
                    ? "Your settings will be encrypted on this computer before they leave it, so only your computers can read them."
                    : "HeyMouse will keep one small file in a folder you already sync, like Syncthing, Nextcloud or Dropbox."}
                </span>
              </div>
            </div>
          </Card>
        </div>
      </div>
    </div>
  );
}
