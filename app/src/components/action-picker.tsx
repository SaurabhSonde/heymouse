// The searchable list of actions a control can be set to, with a recorder
// for your own keyboard shortcut and a box for a command to run. Used by the
// Buttons screen and the Action ring screen.
import { useEffect, useMemo, useRef, useState, type KeyboardEvent } from "react";
import { Icon } from "@/components/icon";
import { Kbd } from "@/components/kbd";
import { Button } from "@/components/ui/button";
import type { Choice, Settings } from "@/lib/backend";
import { keysOf } from "@/lib/bindings";
import { cn } from "@/lib/utils";

type View = "list" | "shortcut" | "command";

function Row({
  on,
  label,
  detail,
  keys,
  icon,
  disabled,
  onClick,
}: {
  on: boolean;
  label: string;
  detail?: string;
  keys?: string[];
  icon?: "plus" | "shell" | "chev";
  disabled?: boolean;
  onClick: () => void;
}) {
  return (
    <button
      type="button"
      aria-pressed={on}
      disabled={disabled}
      onClick={onClick}
      className={cn(
        "flex min-h-9 w-full items-center gap-2 rounded-lg py-1.5 pr-2 pl-3 text-left text-body transition-colors duration-100",
        on ? "bg-acc/9 font-medium" : "hover:bg-ink/4.5",
        disabled && "pointer-events-none",
      )}
    >
      <span className="min-w-0 flex-1">
        <span className="block truncate">{label}</span>
        {detail && <span className="block truncate font-mono text-caption font-normal text-sub">{detail}</span>}
      </span>
      {keys && keys.length > 0 && (
        <span className="flex flex-none gap-1">
          {keys.map((k) => (
            <Kbd key={k}>{k}</Kbd>
          ))}
        </span>
      )}
      {icon && !on && <Icon name={icon} className="size-3.5 flex-none text-faint" />}
      <Icon name="check" className={cn("size-3.5 flex-none text-acc-ink", !on && "hidden")} />
    </button>
  );
}

// KeyboardEvent.code to the names the service reads (crates/heymouse-actions/src/keys.rs).
const MODIFIER_CODES: Record<string, string> = {
  ControlLeft: "Ctrl",
  ControlRight: "RCtrl",
  AltLeft: "Alt",
  AltRight: "AltGr",
  ShiftLeft: "Shift",
  ShiftRight: "RShift",
  MetaLeft: "Super",
  MetaRight: "RSuper",
  OSLeft: "Super",
  OSRight: "RSuper",
};
const MODIFIER_ORDER = ["Ctrl", "Alt", "Shift", "Super", "RCtrl", "AltGr", "RShift", "RSuper"];

const KEY_CODES: Record<string, string> = {
  Escape: "Esc",
  Enter: "Enter",
  NumpadEnter: "Enter",
  Space: "Space",
  Backspace: "Backspace",
  Delete: "Delete",
  Insert: "Insert",
  Home: "Home",
  End: "End",
  PageUp: "PageUp",
  PageDown: "PageDown",
  ArrowUp: "Up",
  ArrowDown: "Down",
  ArrowLeft: "Left",
  ArrowRight: "Right",
  CapsLock: "CapsLock",
  ContextMenu: "Menu",
  PrintScreen: "Print",
  Pause: "Pause",
  ScrollLock: "ScrollLock",
  NumLock: "NumLock",
  Tab: "Tab",
  Minus: "Minus",
  Equal: "Equal",
  BracketLeft: "BracketLeft",
  BracketRight: "BracketRight",
  Semicolon: "Semicolon",
  Quote: "Apostrophe",
  Backquote: "Grave",
  Backslash: "Backslash",
  Comma: "Comma",
  Period: "Period",
  Slash: "Slash",
  MediaPlayPause: "PlayPause",
  MediaTrackNext: "NextTrack",
  MediaTrackPrevious: "PreviousTrack",
  MediaStop: "StopMedia",
  AudioVolumeUp: "VolumeUp",
  AudioVolumeDown: "VolumeDown",
  AudioVolumeMute: "Mute",
};

/** The service's name for a key, or null for one it doesn't know. */
export function keyName(code: string): string | null {
  if (MODIFIER_CODES[code]) return MODIFIER_CODES[code];
  if (/^Key[A-Z]$/.test(code)) return code.slice(3);
  if (/^Digit[0-9]$/.test(code)) return code.slice(5);
  if (/^Numpad[0-9]$/.test(code)) return code.slice(6);
  if (/^F([1-9]|1[0-9]|2[0-4])$/.test(code)) return code;
  return KEY_CODES[code] ?? null;
}

/** Orders recorded keys the way the service prints them: modifiers first. */
export function shortcutText(keys: string[]): string {
  const mods = MODIFIER_ORDER.filter((m) => keys.includes(m));
  const rest = keys.filter((k) => !MODIFIER_ORDER.includes(k));
  return [...mods, ...rest].join("+");
}

function ShortcutRecorder({
  initial,
  busy,
  onSave,
  onBack,
}: {
  initial: string[];
  busy: boolean;
  onSave: (text: string) => void;
  onBack: () => void;
}) {
  const [keys, setKeys] = useState<string[]>(initial);
  const [typed, setTyped] = useState("");
  const [unknown, setUnknown] = useState<string | null>(null);
  const [listening, setListening] = useState(false);
  // Keys still down. A new press after everything was let go starts over.
  const down = useRef(new Set<string>());
  // Opening the recorder is the ask to record, so start listening at once.
  const box = useRef<HTMLDivElement>(null);
  useEffect(() => box.current?.focus(), []);

  function onKeyDown(e: KeyboardEvent) {
    // Plain Tab and Shift+Tab still move focus, so the keyboard can leave.
    if (e.code === "Tab" && !e.ctrlKey && !e.altKey && !e.metaKey) return;
    e.preventDefault();
    if (e.repeat) return;
    const name = keyName(e.code);
    if (!name) {
      setUnknown(e.key);
      return;
    }
    setUnknown(null);
    setTyped("");
    if (down.current.size === 0) setKeys([]);
    down.current.add(name);
    setKeys((ks) => {
      const isMod = MODIFIER_ORDER.includes(name);
      // Only one key besides the modifiers: a second one replaces the first.
      const kept = isMod ? ks : ks.filter((k) => MODIFIER_ORDER.includes(k));
      return kept.includes(name) ? kept : [...kept, name];
    });
  }

  function onKeyUp(e: KeyboardEvent) {
    const name = keyName(e.code);
    if (name) down.current.delete(name);
  }

  const text = typed.trim() ? typed.trim().replace(/\s*\+\s*/g, "+") : shortcutText(keys);

  return (
    <div className="flex flex-col gap-3 px-2 pb-2">
      <button
        type="button"
        onClick={onBack}
        className="-ml-1 inline-flex h-7 w-fit items-center gap-1 rounded-md pr-2 pl-1 text-small text-sub transition-colors hover:bg-ink/5 hover:text-ink"
      >
        <Icon name="chev" className="size-3.5 rotate-180" />
        All actions
      </button>
      <div>
        <h3 className="text-label font-semibold">Keyboard shortcut</h3>
        <p className="mt-0.5 text-small text-sub">Press the keys together. Press again to start over.</p>
      </div>
      <div
        ref={box}
        tabIndex={0}
        role="textbox"
        aria-label="Press the keys for the shortcut"
        onKeyDown={onKeyDown}
        onKeyUp={onKeyUp}
        onFocus={() => setListening(true)}
        onBlur={() => {
          setListening(false);
          down.current.clear();
        }}
        className={cn(
          "flex min-h-16 cursor-text flex-wrap items-center justify-center gap-1.5 rounded-xl px-3 py-3 outline-none transition-[box-shadow,background-color] duration-150",
          listening
            ? "bg-card shadow-[0_0_0_1px_rgb(var(--line)/0.14),0_0_0_4px_rgb(var(--acc)/0.14)]"
            : "bg-ink/4.5 hover:bg-ink/6",
        )}
      >
        {keys.length > 0 && !typed.trim() ? (
          keys.map((k, i) => (
            <span key={k} className="flex items-center gap-1.5">
              {i > 0 && <span className="text-caption text-faint">+</span>}
              <Kbd size="lg">{k}</Kbd>
            </span>
          ))
        ) : (
          <span className="text-small text-faint">{listening ? "Press the keys now" : "Click here to record"}</span>
        )}
      </div>
      {unknown && <p className="text-meta text-acc-ink">HeyMouse can't send the {unknown} key yet. Try another.</p>}
      <label className="flex flex-col gap-1.5">
        <span className="text-meta text-sub">
          Or type it, like <span className="font-mono">Super+E</span>. Keys GNOME keeps for itself can only be typed.
        </span>
        <input
          value={typed}
          onChange={(e) => setTyped(e.target.value)}
          placeholder={shortcutText(keys) || "Ctrl+Alt+T"}
          spellCheck={false}
          className="h-9 rounded-lg bg-ink/4.5 px-3 font-mono text-small outline-none transition-[box-shadow,background-color] placeholder:text-faint focus:bg-card focus:shadow-[0_0_0_1px_rgb(var(--line)/0.14),0_0_0_4px_rgb(var(--acc)/0.14)]"
        />
      </label>
      <div className="flex justify-end gap-2">
        <Button type="button" variant="ghost" size="sm" onClick={onBack}>
          Cancel
        </Button>
        <Button type="button" size="sm" disabled={!text || busy} onClick={() => onSave(`key:${text}`)}>
          Use this shortcut
        </Button>
      </div>
    </div>
  );
}

function CommandBox({
  initial,
  busy,
  onSave,
  onBack,
}: {
  initial: string;
  busy: boolean;
  onSave: (text: string) => void;
  onBack: () => void;
}) {
  const [cmd, setCmd] = useState(initial);
  return (
    <form
      className="flex flex-col gap-3 px-2 pb-2"
      onSubmit={(e) => {
        e.preventDefault();
        if (cmd.trim()) onSave(`run:${cmd.trim()}`);
      }}
    >
      <button
        type="button"
        onClick={onBack}
        className="-ml-1 inline-flex h-7 w-fit items-center gap-1 rounded-md pr-2 pl-1 text-small text-sub transition-colors hover:bg-ink/5 hover:text-ink"
      >
        <Icon name="chev" className="size-3.5 rotate-180" />
        All actions
      </button>
      <div>
        <h3 className="text-label font-semibold">Run a command</h3>
        <p className="mt-0.5 text-small text-sub">It runs as you, the way a terminal would run it.</p>
      </div>
      <input
        autoFocus
        value={cmd}
        onChange={(e) => setCmd(e.target.value)}
        placeholder="gnome-calculator"
        spellCheck={false}
        aria-label="Command"
        className="h-9 rounded-lg bg-ink/4.5 px-3 font-mono text-small outline-none transition-[box-shadow,background-color] placeholder:text-faint focus:bg-card focus:shadow-[0_0_0_1px_rgb(var(--line)/0.14),0_0_0_4px_rgb(var(--acc)/0.14)]"
      />
      <div className="flex justify-end gap-2">
        <Button type="button" variant="ghost" size="sm" onClick={onBack}>
          Cancel
        </Button>
        <Button type="submit" size="sm" disabled={!cmd.trim() || busy}>
          Use this command
        </Button>
      </div>
    </form>
  );
}

function matches(c: Choice, group: string, q: string): boolean {
  if (!q) return true;
  const hay = `${c.label} ${c.keys.join("+")} ${group}`.toLowerCase();
  return q
    .toLowerCase()
    .split(/\s+/)
    .every((w) => hay.includes(w));
}

/**
 * The action list. `value` is the binding set now. `exclude` takes bindings
 * that make no sense where this picker is used, such as Gestures on a
 * gesture direction.
 */
export function ActionPicker({
  settings,
  value,
  exclude = [],
  busy,
  onPick,
}: {
  settings: Settings;
  value: string | null;
  exclude?: string[];
  busy: boolean;
  onPick: (binding: string) => void;
}) {
  const [q, setQ] = useState("");
  const [view, setView] = useState<View>("list");

  const known = useMemo(
    () => new Set(settings.catalog.flatMap((g) => g.choices.map((c) => c.binding))),
    [settings.catalog],
  );
  const customKey = value?.startsWith("key:") && !known.has(value) ? value : null;
  const command = value?.startsWith("run:") ? value.slice(4).trim() : null;

  const groups = settings.catalog
    .filter((g) => g.name !== "Other")
    .map((g) => ({ ...g, choices: g.choices.filter((c) => !exclude.includes(c.binding) && matches(c, g.name, q)) }))
    .filter((g) => g.choices.length > 0);
  const other = settings.catalog.find((g) => g.name === "Other")?.choices.filter((c) => matches(c, "Custom", q)) ?? [];
  const showCommand = matches({ binding: "", label: "Run a command", keys: [] }, "Custom", q);
  const nothing = groups.length === 0 && other.length === 0 && !showCommand;
  // With nothing else to show, the recorder stays, so you can always make your own.
  const showShortcut = nothing || matches({ binding: "", label: "Keyboard shortcut", keys: [] }, "Custom", q);

  const pick = (b: string) => {
    setView("list");
    if (b !== value) onPick(b);
  };

  if (view === "shortcut")
    return (
      <ShortcutRecorder initial={customKey ? keysOf(customKey) : []} busy={busy} onSave={pick} onBack={() => setView("list")} />
    );
  if (view === "command")
    return <CommandBox initial={command ?? ""} busy={busy} onSave={pick} onBack={() => setView("list")} />;

  return (
    <div>
      <label className="mx-2 mb-1 flex h-9 items-center gap-2 rounded-lg bg-ink/4.5 px-3 text-faint transition-[box-shadow,background-color] focus-within:bg-card focus-within:shadow-[0_0_0_1px_rgb(var(--line)/0.14),0_0_0_4px_rgb(var(--acc)/0.14)]">
        <Icon name="search" className="size-3.5" />
        <input
          type="search"
          value={q}
          onChange={(e) => setQ(e.target.value)}
          placeholder="Search actions"
          aria-label="Search actions"
          className="min-w-0 flex-1 bg-transparent text-body text-ink outline-none placeholder:text-faint focus-visible:shadow-none [&::-webkit-search-cancel-button]:hidden"
        />
      </label>

      {groups.map((g) => (
        <section key={g.name}>
          <h4 className="px-3 pt-4 pb-1 text-caption font-medium text-faint">{g.name}</h4>
          {g.choices.map((c) => (
            <Row
              key={c.binding}
              on={c.binding === value}
              label={c.label}
              keys={c.keys}
              disabled={busy}
              onClick={() => pick(c.binding)}
            />
          ))}
        </section>
      ))}

      {(showShortcut || showCommand || other.length > 0) && (
        <section>
          <h4 className="px-3 pt-4 pb-1 text-caption font-medium text-faint">Custom</h4>
          {showShortcut && (
            <Row
              on={customKey !== null}
              label="Keyboard shortcut…"
              keys={customKey ? keysOf(customKey) : undefined}
              icon="chev"
              disabled={busy}
              onClick={() => setView("shortcut")}
            />
          )}
          {showCommand && (
            <Row
              on={command !== null}
              label="Run a command…"
              detail={command ?? undefined}
              icon="chev"
              disabled={busy}
              onClick={() => setView("command")}
            />
          )}
          {other.map((c) => (
            <Row key={c.binding} on={c.binding === value} label={c.label} disabled={busy} onClick={() => pick(c.binding)} />
          ))}
        </section>
      )}

      {nothing && !matches({ binding: "", label: "Keyboard shortcut", keys: [] }, "Custom", q) && (
        <p className="px-3 pt-3 pb-1 text-small text-sub">No actions match. Pick Keyboard shortcut to record your own.</p>
      )}
    </div>
  );
}
