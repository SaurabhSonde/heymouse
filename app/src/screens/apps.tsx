import { useEffect, useState } from "react";
import { Icon } from "@/components/icon";
import { LiveDot } from "@/components/live-dot";
import { SLOT_NAMES } from "@/components/mouse/models";
import { Card, Row } from "@/components/section";
import { Sheet } from "@/components/sheet";
import { ErrorLine, Note, useEditRunner } from "@/components/side-panel";
import { Toast, useToast } from "@/components/toast";
import { Button } from "@/components/ui/button";
import { backend, type Edit, type Profile, type RecentApp, type Settings } from "@/lib/backend";
import { ALL_APPS, chain, label, profileName, resolve, type Kind } from "@/lib/bindings";
import type { Navigate } from "@/lib/screens";
import { cn } from "@/lib/utils";
import { GESTURE_NAMES, GESTURES } from "@/screens/buttons";
import { RING_NAMES, RING_SLOTS } from "@/screens/ring";

/** Two letters for an app's mark: the first of each word, or its first two. */
function initials(name: string): string {
  const words = name.split(/[\s._-]+/).filter(Boolean);
  const two = words.length > 1 ? words[0][0] + words[1][0] : (words[0] ?? "?").slice(0, 2);
  return two.slice(0, 1).toUpperCase() + two.slice(1);
}

function Mark({ id, name, site, size = "md" }: { id: string; name: string; site?: boolean; size?: "md" | "lg" }) {
  return (
    <span
      aria-hidden="true"
      className={cn(
        "flex flex-none items-center justify-center bg-ink/7 font-mono font-semibold tracking-[0.02em] text-ink",
        size === "lg" ? "size-10 rounded-xl text-meta" : "size-7 rounded-lg text-[10px]",
        site && "rounded-full",
      )}
    >
      {id === ALL_APPS ? <span className="size-1.5 rounded-full bg-current" /> : initials(name)}
    </span>
  );
}

/** Every control a profile can change, in the order the other screens show them. */
const CONTROLS: { kind: Kind; slot: string; name: string }[] = [
  ...Object.entries(SLOT_NAMES)
    .filter(([slot]) => slot !== "left")
    .map(([slot, name]) => ({ kind: "buttons" as Kind, slot, name })),
  ...GESTURES.map((d) => ({
    kind: "gestures" as Kind,
    slot: d,
    name: `Gesture · ${GESTURE_NAMES[d].replace("Swipe ", "")}`,
  })),
  ...RING_SLOTS.map((s) => ({ kind: "ring" as Kind, slot: s, name: `Ring · ${RING_NAMES[s]}` })),
];

type Diff = { name: string; was: string; now: string };

/** Where a profile does something different from All apps. */
function diffs(settings: Settings, id: string): Diff[] {
  if (id === ALL_APPS) return [];
  const out: Diff[] = [];
  for (const c of CONTROLS) {
    const now = resolve(settings.config, id, c.kind, c.slot).binding;
    const was = resolve(settings.config, ALL_APPS, c.kind, c.slot).binding;
    if (now !== was) out.push({ name: c.name, was: label(settings, was), now: label(settings, now) });
  }
  return out;
}

/** All apps, then app profiles by name, each followed by the sites that fall back to it. */
function ordered(settings: Settings): string[] {
  const profiles = settings.config.profiles;
  const byName = (a: string, b: string) => profiles[a].name.localeCompare(profiles[b].name);
  const ids = Object.keys(profiles).filter((id) => id !== ALL_APPS);
  const sites = ids.filter((id) => profiles[id].kind === "site").sort(byName);
  const out = [ALL_APPS];
  for (const app of ids.filter((id) => profiles[id].kind !== "site").sort(byName)) {
    out.push(app, ...sites.filter((s) => profiles[s].parent === app));
  }
  return [...out, ...sites.filter((s) => !out.includes(s))];
}

function changesText(n: number): string {
  return n ? `${n} ${n === 1 ? "change" : "changes"} from All apps` : "Same as All apps";
}

function matchText(id: string, p: Profile): string {
  if (id === ALL_APPS) return "Used by every app without its own profile";
  if (p.kind === "site") return `Pages on ${p.match ?? ""}, in your browser`;
  return `Windows of ${p.match ?? p.name}`;
}

/** The profiles down the left, as in the app design. */
function ProfileList({
  settings,
  selected,
  onSelect,
  onAdd,
}: {
  settings: Settings;
  selected: string;
  onSelect: (id: string) => void;
  onAdd: () => void;
}) {
  return (
    <nav
      aria-label="Profiles"
      className="flex flex-col gap-0.5 rounded-xl bg-card p-2 shadow-card @min-[46rem]:w-[264px] @min-[46rem]:flex-none @min-[46rem]:overflow-y-auto"
    >
      <div className="mb-1 flex h-9 items-center justify-between pr-1 pl-3">
        <span className="text-micro font-semibold tracking-[0.08em] text-faint uppercase">Profiles</span>
        <button
          type="button"
          onClick={onAdd}
          className="flex h-7 items-center gap-1.5 rounded-lg px-2 text-small font-medium text-sub transition-colors duration-150 hover:bg-ink/5 hover:text-ink"
        >
          <Icon name="plus" className="size-3.5" />
          Add app
        </button>
      </div>
      {ordered(settings).map((id) => {
        const p = settings.config.profiles[id];
        const name = profileName(settings, id);
        const site = p.kind === "site";
        const on = id === selected;
        return (
          <button
            key={id}
            type="button"
            aria-current={on ? "true" : undefined}
            onClick={() => onSelect(id)}
            className={cn(
              "flex min-h-12 w-full items-center gap-3 rounded-[10px] py-2 pr-3 pl-2 text-left transition-colors duration-150",
              on ? "bg-ink/5.5" : "hover:bg-ink/4",
              site && "pl-7",
            )}
          >
            <Mark id={id} name={name} site={site} />
            <span className="min-w-0 flex-1">
              <span className="block truncate text-label leading-tight font-medium">{name}</span>
              <span className="block truncate text-meta text-sub">
                {id === ALL_APPS ? "Default for everything else" : changesText(diffs(settings, id).length)}
              </span>
            </span>
            {id === settings.activeProfile && (
              <span title="In front now" aria-label="in front now" className="flex">
                <LiveDot />
              </span>
            )}
          </button>
        );
      })}
      <div className="mt-auto pt-2">
        <Note>Every profile starts from All apps. Change one control and everything else carries over.</Note>
      </div>
    </nav>
  );
}

/** Apps used lately without a profile, to add one. */
function AddSheet({
  open,
  onOpenChange,
  onAdd,
  busy,
  error,
}: {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  onAdd: (app: RecentApp) => void;
  busy: boolean;
  error: string | null;
}) {
  const [apps, setApps] = useState<RecentApp[] | null>(null);
  const [readError, setReadError] = useState<string | null>(null);
  useEffect(() => {
    if (!open) return;
    let live = true;
    setApps(null);
    setReadError(null);
    backend
      .recentApps()
      .then((a) => live && setApps(a))
      .catch((e) => live && setReadError(String(e)));
    return () => {
      live = false;
    };
  }, [open]);

  return (
    <Sheet
      open={open}
      onOpenChange={onOpenChange}
      title="Add an app"
      description="Apps you've used on this computer lately. A new profile starts from All apps."
      footer="Not listed? Bring the app to the front once, then come back here."
    >
      <div className="max-h-[320px] overflow-y-auto p-2">
        {readError ? (
          <p className="px-3 py-3 text-body text-sub">The list couldn't be read: {readError}</p>
        ) : apps === null ? (
          <p className="px-3 py-3 text-body text-sub">Looking for apps…</p>
        ) : apps.length === 0 ? (
          <p className="px-3 py-3 text-body text-sub">Every app you've used lately already has a profile.</p>
        ) : (
          apps.map((a) => (
            <div key={a.id} className="flex min-h-14 items-center gap-3 rounded-[10px] py-2 pr-2 pl-2">
              <span className="flex size-8 flex-none items-center justify-center rounded-[10px] bg-ink/7 font-mono text-[10px] font-semibold tracking-[0.02em]">
                {initials(a.name)}
              </span>
              <span className="min-w-0 flex-1">
                <span className="block truncate text-label leading-tight font-medium">{a.name}</span>
                <span className="block truncate font-mono text-caption text-sub">{a.id}</span>
              </span>
              {a.preset && (
                <span
                  title={`Starts with HeyMouse's ${a.preset} shortcuts`}
                  className="inline-flex h-6 flex-none items-center rounded-full bg-ink/5.5 px-2.5 text-caption font-medium whitespace-nowrap text-sub"
                >
                  Has a preset
                </span>
              )}
              <Button variant="outline" size="sm" className="h-7 flex-none" disabled={busy} onClick={() => onAdd(a)}>
                Add
              </Button>
            </div>
          ))
        )}
      </div>
      <ErrorLine error={error} />
    </Sheet>
  );
}

/** Asks before a profile goes, since its changes go with it. */
function RemoveSheet({
  settings,
  id,
  open,
  onOpenChange,
  onRemove,
  busy,
  error,
}: {
  settings: Settings;
  id: string;
  open: boolean;
  onOpenChange: (open: boolean) => void;
  onRemove: () => void;
  busy: boolean;
  error: string | null;
}) {
  const name = profileName(settings, id);
  const parent = profileName(settings, settings.config.profiles[id]?.parent ?? ALL_APPS);
  const n = diffs(settings, id).length;
  return (
    <Sheet
      open={open}
      onOpenChange={onOpenChange}
      title={`Remove ${name}?`}
      description={
        n
          ? `Its ${n} ${n === 1 ? "change goes" : "changes go"} with it, and ${name} uses ${parent} again.`
          : `${name} uses ${parent} again.`
      }
    >
      <ErrorLine error={error} />
      <div className="flex justify-end gap-2 px-5 pt-2 pb-5">
        <Button variant="outline" size="sm" onClick={() => onOpenChange(false)}>
          Keep it
        </Button>
        <Button size="sm" disabled={busy} onClick={onRemove}>
          Remove
        </Button>
      </div>
    </Sheet>
  );
}

/** The chosen profile: what it changes and how HeyMouse spots it. */
function Detail({
  settings,
  id,
  onNavigate,
  onRemove,
}: {
  settings: Settings;
  id: string;
  onNavigate: Navigate;
  onRemove: () => void;
}) {
  const p = settings.config.profiles[id];
  const name = profileName(settings, id);
  const all = id === ALL_APPS;
  const site = p.kind === "site";
  const changes = diffs(settings, id);
  const uses = chain(settings.config, id);

  return (
    <div className="flex min-w-0 flex-1 flex-col gap-4">
      <div className="flex flex-wrap items-center gap-4 rounded-xl bg-card px-5 py-4 shadow-card">
        <Mark id={id} name={name} site={site} size="lg" />
        <div className="min-w-0 flex-1">
          <h2 className="truncate text-title font-semibold tracking-[-0.01em]">{name}</h2>
          <p className="mt-0.5 truncate text-small text-sub">{matchText(id, p)}</p>
        </div>
        <div className="flex flex-none items-center gap-2">
          <Button variant="outline" size="sm" onClick={() => onNavigate("ring", { profile: id })}>
            <Icon name="ring" className="size-3.5" />
            Edit ring
          </Button>
          <Button size="sm" onClick={() => onNavigate("buttons", { profile: id })}>
            <Icon name="buttons" className="size-3.5" />
            Edit buttons
          </Button>
        </div>
      </div>

      <div className="flex flex-wrap items-center gap-2 px-1" aria-label="Falls back to">
        <span className="text-meta text-faint">Uses</span>
        {uses.map((u, i) => (
          <span key={u} className="flex items-center gap-2">
            <span className="inline-flex h-6 items-center rounded-full bg-ink/5.5 px-2.5 text-caption font-medium text-ink">
              {profileName(settings, u)}
            </span>
            {i < uses.length - 1 && <Icon name="left" className="size-3.5 text-faint" />}
          </span>
        ))}
      </div>

      {all ? (
        <Note>
          These are your everyday settings. Every app without a profile of its own uses them, and every profile starts
          from them.
        </Note>
      ) : changes.length ? (
        <Card
          title={changesText(changes.length)}
          aside={<span className="text-meta text-faint">Everything else matches</span>}
        >
          <ul>
            {changes.map((d, i) => (
              <li
                key={d.name}
                className={cn(
                  "grid min-h-12 grid-cols-[minmax(0,1fr)_minmax(0,1fr)] items-center gap-3 py-2 text-body @min-[40rem]:grid-cols-[minmax(0,1.1fr)_minmax(0,1fr)_16px_minmax(0,1.2fr)]",
                  i > 0 && "border-t border-line/6",
                )}
              >
                <span className="truncate text-sub">{d.name}</span>
                <span className="hidden truncate text-faint line-through decoration-faint/50 @min-[40rem]:block">
                  {d.was}
                </span>
                <Icon name="right" className="hidden size-3.5 text-faint @min-[40rem]:block" />
                <span className="truncate font-medium">
                  <span className="sr-only">{d.was}, now </span>
                  {d.now}
                </span>
              </li>
            ))}
          </ul>
        </Card>
      ) : (
        <Note>Same as All apps for now. Anything you change here stays with {name}.</Note>
      )}

      <Card title="How HeyMouse spots it">
        <Row
          first
          title={all ? "Always on" : site ? "When a page on this site is open" : "When this app comes to the front"}
          detail={
            all
              ? "Used whenever no other profile matches"
              : site
                ? "Needs the browser add-on, which comes in a later version"
                : "HeyMouse switches the moment one of its windows is in front"
          }
        >
          {!all && (
            <span className="inline-flex h-6 max-w-[200px] items-center truncate rounded-full bg-ink/5.5 px-2.5 font-mono text-caption text-ink">
              {p.match}
            </span>
          )}
        </Row>
        {!all && (
          <Row title="Remove this profile" detail={`${name} goes back to ${profileName(settings, p.parent ?? ALL_APPS)}`}>
            <Button variant="outline" size="sm" onClick={onRemove}>
              Remove
            </Button>
          </Row>
        )}
      </Card>
    </div>
  );
}

/** App profiles: what each app does differently, and adding or removing one. */
export function Apps({
  settings,
  onEdit,
  onNavigate,
}: {
  settings: Settings | null;
  onEdit: (e: Edit) => Promise<void>;
  onNavigate: Navigate;
}) {
  const [selected, setSelected] = useState<string>(() => settings?.activeProfile ?? ALL_APPS);
  const [adding, setAdding] = useState(false);
  const [removing, setRemoving] = useState(false);
  // The app just added, to select its profile once the new settings arrive.
  const [pending, setPending] = useState<string | null>(null);
  const { busy, error, setError, run } = useEditRunner(onEdit);
  const { toast, say } = useToast();

  useEffect(() => {
    if (!settings || !pending) return;
    const found = Object.entries(settings.config.profiles).find(([, p]) => p.kind === "app" && p.match === pending);
    if (found) {
      setSelected(found[0]);
      setPending(null);
    }
  }, [settings, pending]);

  if (!settings) {
    return (
      <div className="px-4 pt-1 pb-6">
        <Note icon="warn">HeyMouse isn't running, so its profiles can't be shown. Start it, and this screen fills in.</Note>
      </div>
    );
  }
  const current = settings.config.profiles[selected] ? selected : ALL_APPS;

  // A change that fails keeps its sheet open with the reason in it.
  const add = async (app: RecentApp) => {
    if (!(await run({ kind: "addProfile", name: app.name, match: app.id }))) return;
    setAdding(false);
    setPending(app.id);
    say(app.preset ? `${app.name} added, with its preset` : `${app.name} added, starting from All apps`);
  };

  return (
    <div className="@container h-full">
      <div className="flex flex-col gap-4 px-4 pt-1 pb-6 @min-[46rem]:h-full @min-[46rem]:flex-row @min-[46rem]:gap-2 @min-[46rem]:pb-4 @min-[46rem]:pl-0">
        <ProfileList
          settings={settings}
          selected={current}
          onSelect={setSelected}
          onAdd={() => {
            setError(null);
            setAdding(true);
          }}
        />
        <div className="min-w-0 flex-1 @min-[46rem]:overflow-y-auto @min-[46rem]:pr-2 @min-[46rem]:pl-2">
          <Detail
            settings={settings}
            id={current}
            onNavigate={onNavigate}
            onRemove={() => {
              setError(null);
              setRemoving(true);
            }}
          />
        </div>
      </div>
      <AddSheet
        open={adding}
        onOpenChange={setAdding}
        busy={busy}
        error={adding ? error : null}
        onAdd={(app) => void add(app)}
      />
      {current !== ALL_APPS && (
        <RemoveSheet
          settings={settings}
          id={current}
          open={removing}
          onOpenChange={setRemoving}
          busy={busy}
          error={removing ? error : null}
          onRemove={() => void remove()}
        />
      )}
      <Toast toast={toast} />
    </div>
  );

  async function remove() {
    const name = profileName(settings!, current);
    if (!(await run({ kind: "removeProfile", profile: current }))) return;
    setRemoving(false);
    setSelected(ALL_APPS);
    say(`${name} removed`);
  }
}
