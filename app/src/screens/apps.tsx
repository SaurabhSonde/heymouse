import { useEffect, useMemo, useRef, useState } from "react";
import { AppIcon, preloadIcons } from "@/components/app-icon";
import { Icon } from "@/components/icon";
import { Kbd } from "@/components/kbd";
import { LiveDot } from "@/components/live-dot";
import { SLOT_NAMES } from "@/components/mouse/models";
import { Card, Row } from "@/components/section";
import { Sheet } from "@/components/sheet";
import { ErrorLine, Note, useEditRunner } from "@/components/side-panel";
import { Toast, useToast } from "@/components/toast";
import { Button } from "@/components/ui/button";
import { backend, type Edit, type InstalledApp, type Profile, type Settings } from "@/lib/backend";
import { ALL_APPS, chain, label, profileName, resolve, type Kind } from "@/lib/bindings";
import type { Navigate } from "@/lib/screens";
import { cn } from "@/lib/utils";
import { GESTURE_NAMES, GESTURES } from "@/screens/buttons";
import { RING_NAMES, RING_SLOTS } from "@/screens/ring";

function Mark({
  id,
  name,
  site,
  icon = null,
  size = "md",
}: {
  id: string;
  name: string;
  site?: boolean;
  icon?: string | null;
  size?: "md" | "lg";
}) {
  const box = size === "lg" ? "size-10 rounded-xl" : "size-7 rounded-lg";
  const letters = size === "lg" ? "text-meta" : "text-[10px]";
  if (id === ALL_APPS)
    return (
      <span aria-hidden="true" className={cn("flex flex-none items-center justify-center bg-ink/7 text-ink", box)}>
        <span className="size-1.5 rounded-full bg-current" />
      </span>
    );
  return <AppIcon icon={site ? null : icon} name={name} className={cn(box, site && "rounded-full")} letters={letters} />;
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
  icons,
  selected,
  onSelect,
  onAdd,
}: {
  settings: Settings;
  icons: Record<string, string>;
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
            <Mark id={id} name={name} site={site} icon={icons[id]} />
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

const collator = new Intl.Collator(undefined, { sensitivity: "base", numeric: true });

/** Lower-case without accents, so "cafe" finds "Café". */
function fold(s: string): string {
  return s.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase();
}

/** How well an app fits a search, lower is better, or -1 when it doesn't. */
function rank(a: InstalledApp, q: string): number {
  const name = fold(a.name);
  if (name.startsWith(q)) return 0;
  if (name.split(/[\s._-]+/).some((w) => w.startsWith(q))) return 1;
  if (name.includes(q)) return 2;
  if (fold(a.id).includes(q) || fold(a.desktopId).includes(q)) return 3;
  return -1;
}

type Item = { key: string; app: InstalledApp };
type Group = { name: string | null; items: Item[] };

/** Recent apps to add first, then every app A to Z; while searching, best match first. */
function grouped(apps: InstalledApp[], query: string): Group[] {
  const q = fold(query.trim());
  if (q) {
    const hits = apps
      .map((app) => ({ app, r: rank(app, q) }))
      .filter((h) => h.r >= 0)
      .sort((x, y) => x.r - y.r || collator.compare(x.app.name, y.app.name))
      .map(({ app }) => ({ key: `f:${app.desktopId}`, app }));
    return hits.length ? [{ name: null, items: hits }] : [];
  }
  const recent = apps
    .filter((a) => a.recent !== null && !a.profile)
    .sort((x, y) => x.recent! - y.recent!)
    .slice(0, 5)
    .map((app) => ({ key: `r:${app.desktopId}`, app }));
  const all = [...apps]
    .sort((x, y) => collator.compare(x.name, y.name))
    .map((app) => ({ key: `a:${app.desktopId}`, app }));
  return [...(recent.length ? [{ name: "Used lately", items: recent }] : []), { name: "All apps", items: all }];
}

/** The search's first words in quotes, cut if long. */
function quoted(q: string): string {
  const t = q.trim();
  return `“${t.length > 28 ? `${t.slice(0, 27)}…` : t}”`;
}

/** Every app with a launcher, to give one a profile. */
function AddSheet({
  open,
  onOpenChange,
  apps,
  readError,
  onAdd,
  onShow,
  busy,
  error,
}: {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  /** Null until first read. */
  apps: InstalledApp[] | null;
  readError: string | null;
  onAdd: (app: InstalledApp) => void;
  /** Shows the profile an app already has. */
  onShow: (profile: string) => void;
  busy: boolean;
  error: string | null;
}) {
  const [query, setQuery] = useState("");
  const [active, setActive] = useState(0);
  const [slow, setSlow] = useState(false);
  const search = useRef<HTMLInputElement>(null);
  const list = useRef<HTMLDivElement>(null);

  // Each time it opens: an empty search at the top of the list.
  useEffect(() => {
    if (!open) return;
    setQuery("");
    setActive(0);
    list.current?.scrollTo(0, 0);
    // "Looking for apps" only if reading them takes a while.
    setSlow(false);
    const t = setTimeout(() => setSlow(true), 250);
    return () => clearTimeout(t);
  }, [open]);

  const groups = useMemo(() => (apps ? grouped(apps, query) : []), [apps, query]);
  const items = useMemo(() => groups.flatMap((g) => g.items), [groups]);
  const current = Math.min(active, Math.max(items.length - 1, 0));

  // Icons for the whole list in the background, in list order.
  useEffect(() => {
    if (open && apps) preloadIcons(items.map((i) => i.app.icon));
    // Only when the list arrives, not on every search.
  }, [open, apps]);

  const pick = (app: InstalledApp) => {
    if (busy) return;
    if (app.profile) onShow(app.profile);
    else onAdd(app);
  };

  const moveTo = (i: number) => {
    const n = Math.max(0, Math.min(items.length - 1, i));
    setActive(n);
    const el = list.current?.querySelector<HTMLElement>(`[data-index="${n}"]`);
    el?.scrollIntoView({ block: "nearest" });
  };

  const onKeyDown = (e: React.KeyboardEvent) => {
    const step: Record<string, number> = { ArrowDown: 1, ArrowUp: -1, PageDown: 6, PageUp: -6 };
    if (e.key in step) {
      e.preventDefault();
      moveTo(current + step[e.key]);
    } else if (e.key === "Enter" && items[current]) {
      e.preventDefault();
      pick(items[current].app);
    }
  };

  let index = 0;
  const count = apps?.length ?? 0;
  return (
    <Sheet
      open={open}
      onOpenChange={onOpenChange}
      title="Add an app"
      description="Give an app its own buttons, gestures and ring. It starts from All apps."
      initialFocus={search}
      className="w-[480px]"
      footer={
        <div className="flex h-5 items-center justify-between gap-3">
          <span>{apps ? `${count} ${count === 1 ? "app" : "apps"} on this computer` : " "}</span>
          <span className="flex items-center gap-1.5 text-faint">
            <Kbd>↑</Kbd>
            <Kbd>↓</Kbd>
            <span className="mr-2 ml-0.5">to move</span>
            <Kbd>Enter</Kbd>
            <span className="ml-0.5">{items[current]?.app.profile ? "to view" : "to add"}</span>
          </span>
        </div>
      }
    >
      <div className="px-5 pt-2 pb-2">
        <label className="flex h-9 items-center gap-2 rounded-lg bg-ink/4.5 px-3 text-faint transition-[box-shadow,background-color] focus-within:bg-card focus-within:shadow-[0_0_0_1px_rgb(var(--line)/0.14),0_0_0_4px_rgb(var(--acc)/0.14)]">
          <Icon name="search" className="size-3.5 flex-none" />
          <input
            ref={search}
            type="search"
            value={query}
            onChange={(e) => {
              setQuery(e.target.value);
              setActive(0);
              list.current?.scrollTo(0, 0);
            }}
            onKeyDown={onKeyDown}
            placeholder="Search apps"
            aria-label="Search apps"
            role="combobox"
            aria-expanded="true"
            aria-controls="add-app-list"
            aria-activedescendant={items[current] ? `add-app-${current}` : undefined}
            autoComplete="off"
            spellCheck={false}
            className="min-w-0 flex-1 bg-transparent text-body text-ink outline-none placeholder:text-faint focus-visible:shadow-none [&::-webkit-search-cancel-button]:hidden"
          />
          {query && (
            <button
              type="button"
              aria-label="Clear search"
              onClick={() => {
                setQuery("");
                setActive(0);
                search.current?.focus();
              }}
              className="-mr-1.5 flex size-6 flex-none items-center justify-center rounded-md text-faint transition-colors duration-150 hover:bg-ink/6 hover:text-ink"
            >
              <Icon name="close" className="size-3.5" />
            </button>
          )}
        </label>
      </div>

      <div
        ref={list}
        id="add-app-list"
        role="listbox"
        aria-label="Apps"
        className="h-[344px] overflow-y-scroll overscroll-contain pb-2 pl-2"
      >
        {readError ? (
          <Empty title="The app list couldn't be read" detail={readError} />
        ) : apps === null ? (
          slow && <Empty title="Looking for apps…" />
        ) : apps.length === 0 ? (
          <Empty title="No apps found" detail="Apps you install show up here." />
        ) : items.length === 0 ? (
          <Empty title={`No app matches ${quoted(query)}`} detail="Try another name, or part of its app id." />
        ) : (
          groups.map((g) => (
            <div key={g.name ?? "found"} role="group" aria-label={g.name ?? "Matches"}>
              {g.name && (
                <div className="flex h-8 items-end px-3 pb-1.5 text-caption font-medium text-faint">{g.name}</div>
              )}
              {g.items.map(({ key, app }) => {
                const i = index++;
                const on = i === current;
                return (
                  <div
                    key={key}
                    id={`add-app-${i}`}
                    data-index={i}
                    role="option"
                    aria-selected={on}
                    aria-disabled={busy || undefined}
                    onMouseMove={() => i !== current && setActive(i)}
                    onClick={() => pick(app)}
                    className={cn(
                      "flex h-14 cursor-default items-center gap-3 rounded-[10px] pr-2.5 pl-3 transition-colors duration-100",
                      on && "bg-ink/4.5",
                    )}
                  >
                    <AppIcon icon={app.icon} name={app.name} className="size-8 rounded-[10px]" letters="text-[10px]" />
                    <span className="min-w-0 flex-1">
                      <span className="block truncate text-label leading-tight font-medium">{app.name}</span>
                      <span className="mt-0.5 block truncate font-mono text-caption text-sub">{app.id}</span>
                    </span>
                    {app.preset && !app.profile && (
                      <span
                        title={`Starts with HeyMouse's ${app.preset} shortcuts`}
                        className="inline-flex h-6 flex-none items-center rounded-full bg-ink/5.5 px-2.5 text-caption font-medium whitespace-nowrap text-sub"
                      >
                        Has a preset
                      </span>
                    )}
                    {app.profile ? (
                      <Button
                        variant="ghost"
                        size="sm"
                        tabIndex={-1}
                        title="Show its profile"
                        className="h-7 flex-none text-sub"
                        disabled={busy}
                      >
                        <Icon name="check" className="size-3.5" />
                        Added
                      </Button>
                    ) : (
                      <Button variant="outline" size="sm" tabIndex={-1} className="h-7 flex-none" disabled={busy}>
                        Add
                      </Button>
                    )}
                  </div>
                );
              })}
            </div>
          ))
        )}
      </div>
      <ErrorLine error={error} />
    </Sheet>
  );
}

/** A quiet note in the middle of the list. */
function Empty({ title, detail }: { title: string; detail?: string }) {
  return (
    <div className="flex h-full flex-col items-center justify-center gap-1 px-8 pb-6 text-center">
      <p className="text-body font-medium text-ink">{title}</p>
      {detail && <p className="text-small text-sub">{detail}</p>}
    </div>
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
  icons,
  id,
  onNavigate,
  onRemove,
}: {
  settings: Settings;
  icons: Record<string, string>;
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
        <Mark id={id} name={name} site={site} icon={icons[id]} size="lg" />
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

/** The last app list read, so the add list opens full while it's read again. */
let lastApps: InstalledApp[] | null = null;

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
  const [apps, setApps] = useState<InstalledApp[] | null>(lastApps);
  const [appsError, setAppsError] = useState<string | null>(null);

  useEffect(() => {
    if (!settings || !pending) return;
    const found = Object.entries(settings.config.profiles).find(([, p]) => p.kind === "app" && p.match === pending);
    if (found) {
      setSelected(found[0]);
      setPending(null);
    }
  }, [settings, pending]);

  // The launchers, read again when profiles come or go and when the add
  // list opens, since which apps have profiles or were used lately changes.
  const matches = settings
    ? Object.entries(settings.config.profiles)
        .map(([id, p]) => `${id}=${p.match ?? ""}`)
        .join("\n")
    : null;
  useEffect(() => {
    if (matches === null) return;
    let live = true;
    backend
      .installedApps()
      .then((a) => {
        lastApps = a;
        if (!live) return;
        setApps(a);
        setAppsError(null);
      })
      .catch((e) => live && setAppsError(String(e)));
    return () => {
      live = false;
    };
  }, [matches, adding]);

  // Each profile's app icon, from the launcher whose id it matches best.
  const icons = useMemo(() => {
    const out: Record<string, string> = {};
    for (const a of apps ?? []) {
      if (!a.profile || !a.icon) continue;
      const exact = settings?.config.profiles[a.profile]?.match?.toLowerCase() === a.id.toLowerCase();
      if (exact || !out[a.profile]) out[a.profile] = a.icon;
    }
    return out;
  }, [apps, settings]);

  if (!settings) {
    return (
      <div className="px-4 pt-1 pb-6">
        <Note icon="warn">HeyMouse isn't running, so its profiles can't be shown. Start it, and this screen fills in.</Note>
      </div>
    );
  }
  const current = settings.config.profiles[selected] ? selected : ALL_APPS;

  // A change that fails keeps its sheet open with the reason in it.
  const add = async (app: InstalledApp) => {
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
          icons={icons}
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
            icons={icons}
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
        apps={apps}
        readError={apps ? null : appsError}
        busy={busy}
        error={adding ? error : null}
        onAdd={(app) => void add(app)}
        onShow={(profile) => {
          setAdding(false);
          setSelected(profile);
        }}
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
