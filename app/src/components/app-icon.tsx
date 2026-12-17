// An app's own icon, from its launcher, with its initials while there is
// none. Icons are read by the Rust side and kept here, so a list of a few
// hundred apps asks for each once, a few at a time, the ones on screen first.
import { useEffect, useRef, useState } from "react";
import { backend } from "@/lib/backend";
import { cn } from "@/lib/utils";

/** Two letters for an app's mark: the first of each word, or its first two. */
export function initials(name: string): string {
  const words = name.split(/[\s._-]+/).filter(Boolean);
  const two = words.length > 1 ? words[0][0] + words[1][0] : (words[0] ?? "?").slice(0, 2);
  return two.slice(0, 1).toUpperCase() + two.slice(1);
}

const icons = new Map<string, string | null>();
const waiting = new Map<string, ((url: string | null) => void)[]>();
const queue: string[] = [];
let running = 0;
const AT_ONCE = 4;

function pump() {
  while (running < AT_ONCE && queue.length) {
    const key = queue.shift()!;
    running++;
    backend
      .appIcon(key)
      .catch(() => null)
      .then((url) => {
        icons.set(key, url);
        for (const cb of waiting.get(key) ?? []) cb(url);
        waiting.delete(key);
        running--;
        pump();
      });
  }
}

/** Asks for an icon; `soon` puts it ahead of the ones read in the background. */
function request(key: string, soon: boolean, cb?: (url: string | null) => void) {
  if (icons.has(key)) {
    cb?.(icons.get(key)!);
    return;
  }
  const cbs = waiting.get(key);
  if (cbs) {
    if (cb) cbs.push(cb);
    if (soon) {
      const at = queue.indexOf(key);
      if (at > 0) queue.unshift(...queue.splice(at, 1));
    }
    return;
  }
  waiting.set(key, cb ? [cb] : []);
  if (soon) queue.unshift(key);
  else queue.push(key);
  pump();
}

/** Reads these icons in the background, so scrolling finds them ready. */
export function preloadIcons(keys: (string | null)[]) {
  for (const k of keys) if (k) request(k, false);
}

let observer: IntersectionObserver | null = null;
const onSeen = new WeakMap<Element, () => void>();
function watch(el: Element, cb: () => void): () => void {
  observer ??= new IntersectionObserver((entries) => {
    for (const e of entries) {
      if (!e.isIntersecting) continue;
      onSeen.get(e.target)?.();
      observer!.unobserve(e.target);
      onSeen.delete(e.target);
    }
  });
  onSeen.set(el, cb);
  observer.observe(el);
  return () => {
    observer?.unobserve(el);
    onSeen.delete(el);
  };
}

/**
 * The tile is the same size whatever it shows, so nothing moves when an
 * icon arrives: a blank tile while it's read, then the icon fading in, or
 * the initials when the app has none.
 */
export function AppIcon({
  icon,
  name,
  className,
  letters,
}: {
  icon: string | null;
  name: string;
  /** Size and corners of the tile. */
  className?: string;
  /** Size of the initials. */
  letters?: string;
}) {
  const ref = useRef<HTMLSpanElement>(null);
  const known = icon ? icons.get(icon) : null;
  const [url, setUrl] = useState<string | null | undefined>(known);
  // An icon already read draws at once; a new one fades in when decoded.
  const [shown, setShown] = useState(known !== undefined);

  useEffect(() => {
    if (!icon) {
      setUrl(null);
      return;
    }
    if (icons.has(icon)) {
      setUrl(icons.get(icon));
      return;
    }
    setUrl(undefined);
    setShown(false);
    let live = true;
    const el = ref.current;
    if (!el) return;
    const stop = watch(el, () => request(icon, true, (u) => live && setUrl(u)));
    return () => {
      live = false;
      stop();
    };
  }, [icon]);

  return (
    <span
      ref={ref}
      aria-hidden="true"
      className={cn(
        "relative flex flex-none items-center justify-center font-mono font-semibold tracking-[0.02em] text-ink transition-colors duration-150",
        // The blank tile stays until the icon is drawn, then gives way to it.
        url && shown ? "bg-transparent" : "bg-ink/7",
        letters,
        className,
      )}
    >
      {url ? (
        <img
          src={url}
          alt=""
          draggable={false}
          decoding="async"
          onLoad={() => setShown(true)}
          onError={() => setUrl(null)}
          className={cn(
            "size-full object-contain transition-opacity duration-150",
            shown ? "opacity-100" : "opacity-0",
          )}
        />
      ) : url === null ? (
        initials(name)
      ) : null}
    </span>
  );
}
