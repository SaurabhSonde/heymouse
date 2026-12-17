"use client";
// The HeyMouse landing page. Ported from the approved design (a design-canvas
// page) as one React class component: `vals()` works out every class name
// and text from the state, the way the design's page script did, and
// `render()` is the design's markup. Next.js renders it to HTML at build
// time (src/app/page.tsx) and it hydrates in the browser.
import { Component, Fragment, createRef, type KeyboardEvent, type PointerEvent } from "react";
import {
  APPS, CONTRIBUTING, CONTROLS, DISTROS, FAQ, ISSUES, LEVELS, MACH, NAV, PARTS, RELEASES, RELEASE_LIST, REPO,
  RELEASE, SHOTS, SHOT_NOTES, SLOTS, STAGE, STATUS, SYNC_START, VERSION, type Scr, type SyncState,
} from "./content";
import { mouseSvg } from "./mouse";

const HERO_MOUSE = mouseSvg("hm", true);
const PROFILE_MOUSE = mouseSvg("pm");
const MINI_MOUSE = mouseSvg("mm");

type Detect = { kind: "found" | "other" | "linux"; name?: string };

type S = {
  theme?: "light" | "dark";
  calm?: boolean;
  distro?: number;
  distroPicked?: boolean;
  detect?: Detect;
  auto?: number;
  sec?: string | null;
  part?: number;
  /** Added to the auto-cycle, so it carries on from the last part hovered. */
  partOff?: number;
  shotTab?: Scr;
  shotScr?: Scr;
  shotW?: number;
  shotFade?: string;
  frameSrc?: string;
  /** The preview loads only once its section is near the screen. */
  frameOn?: boolean;
  open?: boolean;
  hover?: number;
  ticks?: number;
  fires?: number;
  fired?: number;
  wedgeDeg?: number;
  showToast?: boolean;
  ox?: number;
  oy?: number;
  px?: number;
  py?: number;
  level?: number;
  canVibrate?: boolean;
  app?: number;
  appTurns?: number;
  row?: number;
  sync?: SyncState[];
  faq?: number;
  copied?: boolean;
  menu?: boolean;
};

// The preview's iframe and the page talk with these messages (see
// app/src/lib/preview.ts).
const TO_APP = "heymouse-site";
const FROM_APP = "heymouse-preview";

/** The HeyMouse mark (logo direction "Wave"): ink body, orange wheel and swing lines. */
function Mark({ width, height }: { width: number; height: number }) {
  return (
    <svg width={width} height={height} viewBox="6.85 4.25 34.29 39.53" aria-hidden="true" style={{ flex: "none" }}>
      <path fill="currentColor" d="M16.66 8.98L16.66 8.98C23.14 7.6 29.52 11.74 30.89 18.23L33.18 28.98C34.56 35.47 30.42 41.84 23.94 43.22L23.94 43.22C17.46 44.6 11.08 40.46 9.71 33.97L7.42 23.22C6.04 16.73 10.18 10.36 16.66 8.98ZM17.6 13.38C16.3 13.66 15.47 14.93 15.75 16.23L16.62 20.34C16.9 21.64 18.17 22.46 19.47 22.19L19.47 22.19C20.76 21.91 21.59 20.64 21.32 19.34L20.44 15.23C20.17 13.94 18.89 13.11 17.6 13.38L17.6 13.38Z" />
      <path fill="#FF5A1F" d="M17.87 14.66L17.87 14.66C18.46 14.53 19.05 14.91 19.17 15.5L20.05 19.61C20.17 20.21 19.79 20.79 19.2 20.92L19.2 20.92C18.6 21.04 18.02 20.66 17.89 20.07L17.02 15.96C16.89 15.37 17.27 14.78 17.87 14.66Z" />
      <path fill="#FF5A1F" d="M25.93 4.55C29.98 4.77 33.98 5.62 37.77 7.07C38.65 7.41 39.08 8.39 38.75 9.27C38.41 10.14 37.43 10.58 36.55 10.24C33.09 8.92 29.45 8.14 25.75 7.95C24.81 7.9 24.09 7.1 24.14 6.16C24.19 5.22 24.99 4.5 25.93 4.55ZM33.31 12.41C35.65 13.12 37.89 14.1 40 15.31C40.81 15.78 41.09 16.82 40.62 17.64C40.15 18.45 39.11 18.73 38.3 18.26C36.41 17.17 34.41 16.3 32.32 15.66C31.42 15.38 30.92 14.43 31.19 13.54C31.47 12.64 32.42 12.13 33.31 12.41Z" />
    </svg>
  );
}

const R = 112;
const SLOT_ANGLE = 45;

export class Page extends Component<object, S> {
  state: S = {};
  frame = createRef<HTMLIFrameElement>();
  private _iv?: ReturnType<typeof setInterval>;
  /** When a hover last started or ended, so the cycle never jumps under the pointer. */
  private _held = 0;
  private _t?: ReturnType<typeof setTimeout>;
  private _timers: ReturnType<typeof setTimeout>[] = [];
  private _io?: IntersectionObserver;
  private _frameIO?: IntersectionObserver;
  private _frameWake?: () => void;
  private _shotRO?: ResizeObserver;
  private _mq?: MediaQueryList;
  private _onScheme?: (ev: MediaQueryListEvent) => void;
  private _top?: () => void;
  private _shotMeasure?: () => void;
  private _onMessage?: (ev: MessageEvent) => void;
  private _onPageShow?: (ev: PageTransitionEvent) => void;

  componentDidMount() {
    const boot: S = {};
    // theme: saved choice first, then the system setting
    try {
      const saved = localStorage.getItem("heymouse-theme");
      this._mq = window.matchMedia("(prefers-color-scheme: dark)");
      boot.theme = saved === "dark" || saved === "light" ? saved : this._mq.matches ? "dark" : "light";
      this._onScheme = (ev) => {
        if (!localStorage.getItem("heymouse-theme")) this.setTheme(ev.matches ? "dark" : "light", false);
      };
      this._mq.addEventListener("change", this._onScheme);
    } catch {
      boot.theme = "light";
    }
    // motion: saved choice first, then the system setting
    try {
      const savedM = localStorage.getItem("heymouse-motion");
      boot.calm = savedM ? savedM === "calm" : window.matchMedia("(prefers-reduced-motion: reduce)").matches;
    } catch {
      boot.calm = false;
    }
    // which Linux: browsers only sometimes say, so fall back to asking
    try {
      const ua = navigator.userAgent || "";
      const uad = (navigator as Navigator & { userAgentData?: { platform?: string } }).userAgentData;
      const plat = ((uad && uad.platform) || navigator.platform || "") + " " + ua;
      let ix = -1,
        name = "";
      if (/Ubuntu|Debian|\bMint\b|Pop!?_?OS|elementary|Zorin/i.test(ua)) {
        ix = 0;
        name = (ua.match(/Ubuntu|Debian|\bMint\b|Pop!?_?OS|elementary|Zorin/i) || ["Ubuntu"])[0];
      } else if (/Fedora|Nobara/i.test(ua)) {
        ix = 1;
        name = (ua.match(/Fedora|Nobara/i) || ["Fedora"])[0];
      } else if (/\bArch\b|Manjaro|EndeavourOS|CachyOS|openSUSE|Gentoo|NixOS/i.test(ua)) {
        ix = 2;
        name = (ua.match(/\bArch\b|Manjaro|EndeavourOS|CachyOS|openSUSE|Gentoo|NixOS/i) || ["Arch"])[0];
      }
      if (ix >= 0) {
        boot.distro = ix;
        boot.detect = { kind: "found", name };
      } else if (/CrOS/i.test(plat)) boot.detect = { kind: "other", name: "ChromeOS" };
      else if (/Android/i.test(plat)) boot.detect = { kind: "other", name: "Android" };
      else if (/Linux|X11/i.test(plat)) boot.detect = { kind: "linux" };
      else if (/Mac|iPhone|iPad/i.test(plat)) boot.detect = { kind: "other", name: /iPhone|iPad/i.test(plat) ? "iOS" : "macOS" };
      else if (/Win/i.test(plat)) boot.detect = { kind: "other", name: "Windows" };
    } catch {
      /* no guess */
    }
    boot.canVibrate = typeof navigator !== "undefined" && typeof navigator.vibrate === "function";
    boot.frameSrc = this.frameUrl("overview", boot.theme === "dark", !!boot.calm);
    this.setState(boot);
    this.paintBody(boot.theme ?? "light", !!boot.calm);
    this._iv = setInterval(() => {
      if (document.hidden) return;
      if (this.state.calm) return;
      const s0 = this.state;
      if ((s0.part ?? -1) >= 0 || (s0.row ?? -1) >= 0 || Date.now() - this._held < 2800) return;
      this.setState((s) => ({ auto: (s.auto || 0) + 1 }));
    }, 2800);
    try {
      const ids = ["preview", "ring", "profiles", "details", "get", "faq"];
      this._io = new IntersectionObserver(
        (entries) => {
          entries.forEach((en) => {
            if (en.isIntersecting) this.setState({ sec: en.target.id });
          });
        },
        { rootMargin: "-45% 0px -50% 0px" },
      );
      ids.forEach((id) => {
        const el = document.getElementById(id);
        if (el) this._io!.observe(el);
      });
      this._top = () => {
        if (window.scrollY < 200 && this.state.sec) this.setState({ sec: null });
      };
      window.addEventListener("scroll", this._top, { passive: true });
    } catch {
      /* no section marks */
    }
    // app preview: zoom the 1304px window to the stage's width
    try {
      this._shotMeasure = () => {
        const el = document.getElementById("shot-stage");
        if (!el) return;
        const cs = getComputedStyle(el);
        const w = Math.round(el.clientWidth - parseFloat(cs.paddingLeft) - parseFloat(cs.paddingRight));
        if (w > 0 && w !== this.state.shotW) this.setState({ shotW: w });
        this.shotFadeCheck();
      };
      this._shotRO = new ResizeObserver(this._shotMeasure);
      const stage = document.getElementById("shot-stage");
      if (stage) this._shotRO.observe(stage);
      window.addEventListener("resize", this._shotMeasure, { passive: true });
      this._shotMeasure();
    } catch {
      /* fixed size */
    }
    // The live preview is a whole app (about 180 kB of script), so it loads
    // when its section is about to scroll into view, or as soon as the
    // visitor scrolls, taps, clicks or types anywhere, whichever comes first.
    // Either way it is ready well before anyone reaches it, but a page that
    // is only opened doesn't pay for it up front.
    const wake = ["scroll", "wheel", "pointerdown", "touchstart", "keydown"] as const;
    const near = () => {
      this._frameIO?.disconnect();
      wake.forEach((ev) => window.removeEventListener(ev, near));
      if (!this.state.frameOn) this.setState({ frameOn: true });
    };
    this._frameWake = near;
    const sec = document.getElementById("preview");
    if (sec && "IntersectionObserver" in window) {
      this._frameIO = new IntersectionObserver(
        (entries) => {
          if (entries.some((en) => en.isIntersecting)) near();
        },
        { rootMargin: "25% 0px" },
      );
      this._frameIO.observe(sec);
      wake.forEach((ev) => window.addEventListener(ev, near, { passive: true, once: true }));
    } else near();
    // the preview says which screen it shows, when you move around inside it
    this._onMessage = (ev: MessageEvent) => {
      const f = this.frame.current;
      if (!f || ev.source !== f.contentWindow || ev.origin !== location.origin) return;
      const d = ev.data as { source?: string; screen?: string; ready?: boolean } | null;
      if (!d || d.source !== FROM_APP) return;
      if (d.ready) this.postToApp({ theme: this.state.theme === "dark" ? "dark" : "light", calm: !!this.state.calm, screen: this.state.shotTab ?? "overview" });
      if (d.screen && d.screen in SHOT_NOTES && d.screen !== this.state.shotScr) this.setState({ shotScr: d.screen as Scr });
    };
    window.addEventListener("message", this._onMessage);
    // Back from another page: the browser may restore this one as it was,
    // with a saved theme that changed meanwhile.
    this._onPageShow = (ev) => {
      if (!ev.persisted) return;
      try {
        const saved = localStorage.getItem("heymouse-theme");
        if ((saved === "dark" || saved === "light") && saved !== this.state.theme) this.setTheme(saved, false);
      } catch {
        /* keep */
      }
    };
    window.addEventListener("pageshow", this._onPageShow);
  }

  componentDidUpdate(_: object, prev: S) {
    const st = this.state;
    if (prev.theme !== st.theme || prev.calm !== st.calm) {
      this.postToApp({ theme: st.theme === "dark" ? "dark" : "light", calm: !!st.calm });
    }
  }

  componentWillUnmount() {
    clearInterval(this._iv);
    this._timers.forEach(clearTimeout);
    clearTimeout(this._t);
    this._io?.disconnect();
    this._frameIO?.disconnect();
    const wake = this._frameWake;
    if (wake) ["scroll", "wheel", "pointerdown", "touchstart", "keydown"].forEach((ev) => window.removeEventListener(ev, wake));
    if (this._top) window.removeEventListener("scroll", this._top);
    this._shotRO?.disconnect();
    if (this._shotMeasure) window.removeEventListener("resize", this._shotMeasure);
    if (this._mq && this._onScheme) this._mq.removeEventListener("change", this._onScheme);
    if (this._onMessage) window.removeEventListener("message", this._onMessage);
    if (this._onPageShow) window.removeEventListener("pageshow", this._onPageShow);
  }

  /** The preview's address: the settings app's demo build, on a screen and theme. */
  frameUrl(screen: Scr, dark: boolean, calm: boolean) {
    return "app-preview/index.html?screen=" + screen + "&theme=" + (dark ? "dark" : "light") + (calm ? "&calm=1" : "");
  }

  postToApp(msg: { screen?: Scr; theme?: "light" | "dark"; calm?: boolean }) {
    try {
      this.frame.current?.contentWindow?.postMessage({ source: TO_APP, ...msg }, location.origin);
    } catch {
      /* not loaded yet: it asks when ready */
    }
  }

  shotGo(id: Scr, i: number) {
    this.setState({ shotTab: id, shotScr: id });
    this.postToApp({ screen: id });
    // keep the picked tab in view when the row scrolls (phones)
    try {
      const row = document.getElementById("shot-tabs");
      if (row && row.scrollWidth > row.clientWidth + 1) {
        const left = 4 + i * 124,
          right = left + 124,
          sl = row.scrollLeft,
          w = row.clientWidth;
        let to = sl;
        if (left - 32 < sl) to = Math.max(0, left - 32);
        else if (right + 32 > sl + w) to = right + 32 - w;
        if (to !== sl) row.scrollTo({ left: to, behavior: this.state.calm ? "auto" : "smooth" });
      }
    } catch {
      /* no scroll */
    }
  }

  shotFadeCheck() {
    const row = document.getElementById("shot-tabs");
    if (!row) return;
    const more = row.scrollWidth - row.clientWidth;
    const f = more <= 1 ? "" : row.scrollLeft <= 2 ? "r" : row.scrollLeft >= more - 2 ? "l" : "lr";
    if (f !== this.state.shotFade) this.setState({ shotFade: f });
  }

  /** The page's own colours and motion, outside React's tree too: the html
   * element carries `dark` and `calm` (set before first paint by the inline
   * script in src/app/layout.tsx), so the body and scroll bars match. */
  paintBody(theme: "light" | "dark", calm: boolean) {
    const dark = theme === "dark";
    const html = document.documentElement;
    html.classList.toggle("dark", dark);
    html.classList.toggle("calm", calm);
    html.style.colorScheme = dark ? "dark" : "light";
    document.querySelector('meta[name="theme-color"]')?.setAttribute("content", dark ? "#0C0C0D" : "#FBFBFA");
  }

  setTheme(theme: "light" | "dark", save: boolean) {
    if (save) {
      try {
        localStorage.setItem("heymouse-theme", theme);
      } catch {
        /* not saved */
      }
    }
    this.paintBody(theme, !!this.state.calm);
    this.setState({ theme });
  }

  setMotion(calm: boolean) {
    try {
      localStorage.setItem("heymouse-motion", calm ? "calm" : "full");
    } catch {
      /* not saved */
    }
    this.paintBody(this.state.theme ?? "light", calm);
    this.setState({ calm });
  }

  later(fn: () => void, ms: number) {
    this._timers.push(setTimeout(fn, ms));
  }

  buzz(pattern: "tick" | "fire") {
    const lvl = this.state.level ?? 2;
    const ms = [0, 6, 12, 22][lvl];
    if (!ms) return;
    try {
      if (navigator.vibrate) navigator.vibrate(pattern === "fire" ? [ms, 50, ms] : ms);
    } catch {
      /* no motor */
    }
  }

  vals() {
    const st = this.state;
    const auto = st.auto || 0;
    const dark = st.theme === "dark";
    const calm = !!st.calm;
    const rootCls =
      "g-root relative min-h-screen bg-base font-sans text-[15px] text-ink antialiased selection:bg-ink selection:text-white transition-colors duration-300" +
      (dark ? " dark" : "") +
      (calm ? " calm" : "");
    const motionOpts = ([["Full", false], ["Calm", true]] as const).map(([name, val]) => ({
      name,
      pressed: calm === val,
      cls: "tap-h h-7 rounded-[7px] px-2.5 text-[12px] font-medium transition-colors duration-200 " + (calm === val ? "bg-white text-ink hair-sm" : "text-sub hover:text-ink"),
      pick: () => this.setMotion(val),
    }));

    // hero: parts of the mouse
    const part = st.part ?? -1;
    const activePart = part >= 0 ? part : (auto + (st.partOff ?? 0)) % 6;
    const leads = PARTS.map((p, i) => {
      const on = i === activePart;
      const ex = p.side === "r" ? 596 : 284,
        hx = p.side === "r" ? 612 : 268;
      return {
        d: "M" + p.x + " " + p.y + "L" + ex + " " + p.ly + "H" + hx,
        cls: "transition-[stroke-opacity] duration-300 ease-out " + (on ? "[stroke-opacity:.85]" : "[stroke-opacity:.16]"),
        ring: "transition-opacity duration-300 ease-out " + (on ? "opacity-100" : "opacity-0"),
        x: p.x,
        y: p.y,
      };
    });
    const labels = PARTS.map((p, i) => {
      const on = i === activePart;
      return {
        name: p.name,
        note: p.note,
        pos: { [p.side === "r" ? "left" : "right"]: "69.5%", top: ((p.ly / 520) * 100).toFixed(2) + "%" },
        cls:
          "pointer-events-auto absolute w-[210px] -translate-y-1/2 rounded-[10px] px-2.5 py-1 outline-none transition-[opacity,background-color] duration-300 ease-out focus-visible:bg-white " +
          (p.side === "l" ? "text-right " : "text-left ") +
          (on ? "opacity-100" : "opacity-40 hover:opacity-100"),
        mcls: "flex items-start gap-3 px-4 py-3 transition-colors duration-500 " + (on ? "bg-white" : "bg-white/70"),
        mdot: "mt-[7px] h-1.5 w-1.5 shrink-0 rounded-full transition-colors duration-500 " + (on ? "bg-accent" : "bg-ink/15"),
        enter: () => {
          this._held = Date.now();
          this.setState({ part: i });
        },
        // Leaving a label keeps it lit and lets the cycle go on from it, so
        // moving between labels never flashes another part.
        leave: () => {
          this._held = Date.now();
          this.setState((s) => ({ part: -1, partOff: (((i - ((s.auto || 0) % 6)) % 6) + 6) % 6 }));
        },
      };
    });
    const sec = st.sec || null;
    const navLinks = NAV.map(([href, id, name]) => {
      const on = sec === id;
      return { href, name, current: on, cls: "u-line no-underline transition-colors duration-200 " + (on ? "text-ink" : "hover:text-ink") };
    });

    // app preview
    const shotScr: Scr = st.shotScr && SHOT_NOTES[st.shotScr] ? st.shotScr : "overview";
    const shotIx = SHOTS.findIndex((t) => t.id === shotScr);
    const shotTabIx = shotIx < 0 ? Math.max(0, SHOTS.findIndex((t) => t.id === (st.shotTab ?? "overview"))) : shotIx;
    const shotKey = (i: number) => (e: KeyboardEvent) => {
      const k = e.key;
      let n = i;
      if (k === "ArrowRight") n = (i + 1) % SHOTS.length;
      else if (k === "ArrowLeft") n = (i + SHOTS.length - 1) % SHOTS.length;
      else if (k === "Home") n = 0;
      else if (k === "End") n = SHOTS.length - 1;
      else return;
      e.preventDefault();
      this.shotGo(SHOTS[n].id, n);
      document.getElementById("shot-tab-" + n)?.focus();
    };
    const shots = SHOTS.map((t, i) => ({
      name: t.name,
      d: t.d,
      soon: !!t.soon,
      id: "shot-tab-" + i,
      tab: i === shotTabIx ? 0 : -1,
      pressed: i === shotIx,
      key: shotKey(i),
      cls:
        "shot-tab relative z-10 inline-flex h-9 shrink-0 items-center justify-center gap-2 rounded-[9px] text-[13px] font-medium transition-colors duration-300 " +
        (i === shotIx ? "text-ink" : "text-sub hover:text-ink"),
      pick: () => this.shotGo(t.id, i),
    }));
    const fadeSide = st.shotFade ?? "r";
    // Before the first measure (and when prerendering) assume a laptop.
    const stageW = st.shotW ?? 1024;
    const fit = stageW / 1304;
    // On phones the window stays at half size and the stage scrolls sideways.
    const narrow = fit < 0.5;
    const shotScale = Math.min(Math.max(fit, 0.5), 1);
    // A transform, not CSS zoom: browsers disagree on how zoom reaches into an
    // iframe, but a scaled box always lays the app out at 1304 x 824.
    const shotBox = { width: `${(1304 * shotScale).toFixed(2)}px`, height: `${(824 * shotScale).toFixed(2)}px`, borderRadius: `${(24 * shotScale).toFixed(2)}px` };
    const shotZoom = { transform: `scale(${shotScale.toFixed(4)})` };

    // ring demo
    const open = !!st.open,
      hover = st.hover ?? -1,
      ticks = st.ticks || 0,
      fires = st.fires || 0,
      fired = st.fired ?? -1;
    const level = st.level ?? 2;
    const pos = (e: PointerEvent<HTMLElement>) => {
      const r = e.currentTarget.getBoundingClientRect();
      return { x: e.clientX - r.left, y: e.clientY - r.top, w: r.width, h: r.height };
    };
    const clampO = (val: number, size: number) => {
      const m = Math.min(160, size / 2);
      return Math.max(m, Math.min(size - m, val));
    };
    // Pick a slot from the pointer. Hysteresis keeps the current slot until the pointer is clearly
    // past a boundary (6 degrees, or 6px around the centre), so small hand tremor cannot flip it.
    const pickIdx = (dx: number, dy: number, cur: number) => {
      const dist = Math.hypot(dx, dy);
      if (dist < (cur >= 0 ? 30 : 36)) return -1;
      const a = ((Math.atan2(dy, dx) * 180) / Math.PI + 90 + 360) % 360; // 0 = top, clockwise
      if (cur >= 0) {
        const off = Math.abs(((((a - cur * SLOT_ANGLE) % 360) + 540) % 360) - 180);
        if (off <= 22.5 + 6) return cur;
      }
      return Math.floor(((a + 22.5) % 360) / SLOT_ANGLE);
    };
    const setHover = (idx: number, extra?: S) => {
      const cur = this.state.hover ?? -1;
      if (idx !== cur) {
        if (idx >= 0) this.buzz("tick");
        // Turn the orange marker the short way round (Lock screen to Show all windows is 45 degrees, not 315),
        // and keep its angle when the pointer returns to the centre so it never spins back to 0.
        const prev = this.state.wedgeDeg ?? 0;
        const wedgeDeg = idx >= 0 ? prev + ((((idx * SLOT_ANGLE - prev) % 360) + 540) % 360) - 180 : prev;
        this.setState({ hover: idx, wedgeDeg, ticks: (this.state.ticks || 0) + (idx >= 0 ? 1 : 0), ...extra });
      } else if (extra) this.setState(extra);
    };
    const fire = (idx: number) => {
      if (idx < 0) {
        this.setState({ open: false, hover: -1 });
        return;
      }
      this.buzz("fire");
      this.setState({ open: false, hover: -1, fired: idx, fires: (this.state.fires || 0) + 1, showToast: true });
      clearTimeout(this._t);
      this._t = setTimeout(() => this.setState({ showToast: false }), 2200);
    };
    const down = (e: PointerEvent<HTMLElement>) => {
      const p = pos(e);
      try {
        e.currentTarget.setPointerCapture(e.pointerId);
      } catch {
        /* no capture */
      }
      const ox = clampO(p.x, p.w),
        oy = clampO(p.y, p.h);
      this.buzz("tick");
      this.setState({ open: true, ox, oy, px: p.x, py: p.y, hover: -1, ticks: (this.state.ticks || 0) + 1, showToast: false });
    };
    const move = (e: PointerEvent<HTMLElement>) => {
      const s = this.state;
      if (!s.open) return;
      const p = pos(e);
      setHover(pickIdx(p.x - (s.ox ?? 0), p.y - (s.oy ?? 0), s.hover ?? -1), { px: p.x, py: p.y });
    };
    const up = () => {
      const s = this.state;
      if (s.open) fire(s.hover ?? -1);
    };
    const cancel = () => this.setState({ open: false, hover: -1 });
    const key = (e: KeyboardEvent<HTMLElement>) => {
      const s = this.state;
      const k = e.key;
      if (!s.open) {
        if (k === "Enter" || k === " ") {
          e.preventDefault();
          const r = e.currentTarget.getBoundingClientRect();
          this.buzz("tick");
          this.setState({ open: true, ox: r.width / 2, oy: r.height / 2, px: r.width / 2, py: r.height / 2 - R, hover: 0, ticks: (s.ticks || 0) + 1, showToast: false });
        }
        return;
      }
      if (k === "ArrowRight" || k === "ArrowDown" || k === "ArrowLeft" || k === "ArrowUp") {
        e.preventDefault();
        const step = k === "ArrowRight" || k === "ArrowDown" ? 1 : 7;
        const cur = s.hover ?? -1;
        const idx = ((cur < 0 ? 0 : cur) + step) % 8;
        const ang = ((-90 + idx * SLOT_ANGLE) * Math.PI) / 180;
        setHover(idx, { px: (s.ox ?? 0) + R * Math.cos(ang), py: (s.oy ?? 0) + R * Math.sin(ang) });
      } else if (k === "Enter" || k === " ") {
        e.preventDefault();
        fire(s.hover ?? -1);
      } else if (k === "Escape") {
        e.preventDefault();
        cancel();
      }
    };

    const slotBase =
      "absolute grid h-[54px] w-[54px] -translate-x-1/2 -translate-y-1/2 place-items-center rounded-full transition-all duration-300 ease-[cubic-bezier(.3,1.5,.5,1)]";
    const slots = SLOTS.map((s, i) => {
      const a = ((-90 + i * SLOT_ANGLE) * Math.PI) / 180;
      const hot = open && i === hover;
      return {
        d: s.d,
        x: open ? (R * Math.cos(a)).toFixed(1) : "0",
        y: open ? (R * Math.sin(a)).toFixed(1) : "0",
        delay: open ? i * 20 : 0,
        cls:
          slotBase +
          (hot
            ? " scale-[1.16] bg-ink text-white shadow-[0_10px_24px_-8px_rgba(11,11,12,.55)]"
            : " bg-white text-ink shadow-[0_0_0_1px_rgba(11,11,12,.08),0_2px_6px_-2px_rgba(11,11,12,.12)]") +
          (open ? " opacity-100" : " opacity-0"),
      };
    });
    const ringCls =
      "absolute left-0 top-0 block transition-[scale,rotate,opacity] duration-500 ease-[cubic-bezier(.3,1.35,.5,1)] " +
      (open ? "scale-100 rotate-0 opacity-100" : "scale-75 -rotate-[20deg] opacity-0");
    const hubCls =
      "absolute left-1/2 top-1/2 grid h-[100px] w-[100px] -translate-x-1/2 -translate-y-1/2 place-items-center rounded-full bg-white px-3 text-center shadow-[0_0_0_1px_rgba(11,11,12,.07)] " +
      (ticks % 2 ? "g-hub-a" : "g-hub-b");
    const hintCls =
      "pointer-events-none absolute inset-0 flex flex-col items-center justify-center text-center transition-[opacity,filter] duration-300 " +
      (open ? "opacity-0 blur-[2px]" : "opacity-100");
    const showToast = !!st.showToast && fired >= 0;
    const toastCls =
      "pointer-events-none absolute bottom-5 left-1/2 flex -translate-x-1/2 items-center gap-2 whitespace-nowrap rounded-full bg-ink py-2 pl-3 pr-4 text-white shadow-[0_16px_40px_-12px_rgba(11,11,12,.6)] transition-all duration-500 ease-[cubic-bezier(.3,1.4,.5,1)] " +
      (showToast && !open ? "translate-y-0 opacity-100" : "translate-y-4 opacity-0");
    const overlayCls =
      "pointer-events-none absolute inset-0 " + (fired === 1 ? (fires % 2 ? "g-flash-a" : "g-flash-b") : fired === 7 ? (fires % 2 ? "g-dim-a" : "g-dim-b") : "");
    const ringState = open ? (hover >= 0 ? "Let go to run it" : "Ring open") : "Ready";
    const stateDot = "inline-block h-1.5 w-1.5 rounded-full transition-colors " + (open ? "bg-accent" : "bg-ink/25");

    const levels = LEVELS.map((n, i) => ({
      name: n,
      pressed: i === level,
      cls: "tap-h h-8 rounded-[9px] text-[12.5px] font-medium transition-all duration-200 " + (i === level ? "bg-white text-ink hair-sm" : "text-sub hover:text-ink"),
      pick: () => {
        this.setState({ level: i });
        const ms = [0, 6, 12, 22][i];
        try {
          if (ms && navigator.vibrate) navigator.vibrate(ms);
        } catch {
          /* no motor */
        }
      },
    }));
    const legend = SLOTS.map((s, i) => ({
      name: s.name,
      d: s.d,
      cls: "flex min-w-0 items-center gap-2 py-1.5 text-[13px] transition-colors duration-300 " + (i === fired || (open && i === hover) ? "text-ink" : "text-sub"),
      dot: i === fired ? "ml-auto h-1.5 w-1.5 shrink-0 rounded-full bg-accent" : "hidden",
    }));

    // per-app
    const appIx = st.app ?? 0;
    const turns = st.appTurns || 0;
    const pickApp = (i: number) => this.setState((s) => ({ app: i, appTurns: (s.appTurns || 0) + 1 }));
    const tabKey = (i: number) => (e: KeyboardEvent) => {
      const k = e.key;
      let n = -1;
      if (k === "ArrowDown" || k === "ArrowRight") n = (i + 1) % APPS.length;
      else if (k === "ArrowUp" || k === "ArrowLeft") n = (i + APPS.length - 1) % APPS.length;
      else if (k === "Home") n = 0;
      else if (k === "End") n = APPS.length - 1;
      if (n < 0) return;
      e.preventDefault();
      pickApp(n);
      document.getElementById("app-tab-" + n)?.focus();
    };
    const apps = APPS.map((a, i) => ({
      name: a.name,
      mono: a.mono,
      hint: a.hint,
      id: "app-tab-" + i,
      tab: i === appIx ? 0 : -1,
      key: tabKey(i),
      pressed: i === appIx,
      cls: "relative z-10 flex h-[52px] w-full items-center gap-3 rounded-[13px] px-3 text-left transition-colors duration-300 " + (i === appIx ? "text-ink" : "text-sub hover:text-ink"),
      badge:
        "grid h-7 w-7 shrink-0 place-items-center rounded-[8px] font-mono text-[11px] font-medium transition-colors duration-300 " +
        (i === appIx ? "bg-ink text-white" : "bg-white text-sub hair-sm"),
      pick: () => pickApp(i),
    }));
    const current = APPS[appIx];
    const rowHover = st.row ?? -1;
    const activeRow = rowHover >= 0 ? rowHover : auto % 4;
    const rows = current.rows.map((action, i) => ({
      n: i + 1,
      control: CONTROLS[i],
      action,
      cls: "flex items-center gap-3.5 border-t border-ink/[.06] py-3.5 first:border-t-0 sm:gap-4",
      badge:
        "grid h-6 w-6 shrink-0 place-items-center rounded-full font-mono text-[11px] transition-colors duration-300 " +
        (i === activeRow ? (i === 3 ? "bg-accent text-white" : "bg-ink text-white") : "bg-canvas text-sub"),
      enter: () => {
        this._held = Date.now();
        this.setState({ row: i });
      },
      leave: () => {
        this._held = Date.now();
        this.setState({ row: -1 });
      },
    }));
    const mk = CONTROLS.map((_, i) => ({
      c: "transition-[fill] duration-300 " + (i === activeRow ? (i === 3 ? "fill-accent" : "fill-ink") : "fill-white"),
      t: "transition-[fill] duration-300 " + (i === activeRow ? "fill-white" : "fill-ink"),
    }));
    const rowsCls = "m-0 mt-5 list-none p-0 " + (turns % 2 ? "g-rows-a" : "g-rows-b");

    // sync (a preview: the sync service isn't built yet)
    const sync = st.sync || SYNC_START;
    const machines = MACH.map((m, i) => {
      const s = sync[i];
      return {
        name: m.name,
        os: m.os,
        icon: m.icon,
        status: STATUS[s],
        cls: "relative flex items-center gap-3 overflow-hidden rounded-[11px] px-2.5 py-2.5 transition-colors duration-500 " + (s === "syncing" ? "bg-white" : ""),
        bar: "block h-full rounded-full " + (s === "synced" ? "w-0" : s === "syncing" ? "g-fill bg-accent" : s === "behind" ? "w-[70%] bg-ink/10" : "w-0"),
        dot: "inline-block h-1.5 w-1.5 rounded-full " + (s === "synced" ? "bg-ink" : s === "syncing" ? "g-blink bg-accent" : s === "behind" ? "bg-accent" : "border border-ink/30"),
        textCls: s === "synced" ? "text-ink" : "text-sub",
      };
    });
    const busy = sync.includes("syncing");
    const allDone = sync.every((s) => s === "synced");
    const apply = () => {
      const cur = this.state.sync || SYNC_START;
      if (cur.includes("syncing") || cur.every((s) => s === "synced")) return;
      const order = [0, 1, 2].filter((i) => cur[i] !== "synced");
      let t = 0;
      order.forEach((i) => {
        this.later(() => {
          const s = [...(this.state.sync || cur)];
          s[i] = "syncing";
          this.setState({ sync: s });
        }, t);
        t += 1100;
        this.later(() => {
          const s = [...(this.state.sync || cur)];
          s[i] = "synced";
          this.setState({ sync: s });
          this.buzz("tick");
        }, t);
        t += 150;
      });
    };
    const applyBase = "inline-flex h-10 items-center gap-2 rounded-[10px] px-4 text-[13.5px] font-medium transition-all duration-300 active:scale-[.98] ";
    const applyCls = applyBase + (allDone ? "bg-white text-ink hair-sm" : busy ? "bg-ink/80 text-white" : "btn-ink bg-ink text-white");
    const applyLabel = allDone ? "All your computers match" : busy ? "Copying your setup…" : "Copy my setup to all computers";
    const applyIcon = allDone ? "M5 12l5 5L19 7" : "M4 12a8 8 0 0 1 14-5.3M20 12a8 8 0 0 1-14 5.3M18 3v4h-4M6 21v-4h4";

    // install
    const distroIx = st.distro ?? 0;
    const distros = DISTROS.map((d, i) => ({
      name: d.name,
      pressed: i === distroIx,
      cls: "tap-h h-8 shrink-0 rounded-[9px] px-3 text-[12.5px] font-medium transition-all duration-200 " + (i === distroIx ? "bg-white text-ink hair-sm" : "text-sub hover:text-ink"),
      pick: () => this.setState({ distro: i, distroPicked: true, copied: false }),
    }));
    const distro = DISTROS[distroIx];
    const cmd = distro.cmd;

    // faq
    const faqOpen = st.faq ?? 0;
    const faqs = FAQ.map(([q, a], i) => {
      const isOpen = i === faqOpen;
      return {
        q,
        a,
        bid: "faq-q-" + i,
        pid: "faq-a-" + i,
        exp: isOpen,
        icon:
          "grid h-7 w-7 shrink-0 place-items-center rounded-full transition-[rotate,background-color,color] duration-300 " +
          (isOpen ? "rotate-45 bg-ink text-white" : "bg-ink/[.04] text-sub group-hover:bg-ink/[.08] group-hover:text-ink"),
        wrap: "grid transition-[grid-template-rows,opacity] duration-300 ease-[cubic-bezier(.3,1,.4,1)] " + (isOpen ? "grid-rows-[1fr] opacity-100" : "invisible grid-rows-[0fr] opacity-0"),
        toggle: () => this.setState((s) => ({ faq: (s.faq ?? 0) === i ? -1 : i })),
      };
    });
    const det = st.detect || { kind: undefined };
    const picked = st.distroPicked;
    const detectNote = picked
      ? "Showing the steps for " + distro.name + "."
      : det.kind === "found"
        ? distroIx === 2
          ? "Looks like you\u2019re on " + det.name + ". There\u2019s no package for it yet, so build it from source."
          : "Looks like you\u2019re on " + det.name + ", so this is your command."
        : det.kind === "other"
          ? "You\u2019re on " + det.name + ". HeyMouse is for Linux, so pick the system you\u2019ll install it on."
          : "Pick your Linux to see its command.";
    const detectDot = "inline-block h-1.5 w-1.5 rounded-full " + (det.kind === "found" && !picked ? "bg-accent" : "bg-ink/20");
    const copied = !!st.copied;

    const menuOpen = !!st.menu;
    const closeMenu = () => {
      if (this.state.menu) this.setState({ menu: false });
    };
    const mnav = navLinks.map((n) => ({ href: n.href, name: n.name, current: n.current, go: closeMenu }));
    return {
      menuCls: "m-nav" + (menuOpen ? " is-open" : ""),
      menuExp: menuOpen,
      menuAria: menuOpen ? "Close menu" : "Open menu",
      menuPath: menuOpen ? "M6 6l12 12M18 6L6 18" : "M4 9h16M4 15h16",
      toggleMenu: () => this.setState((s) => ({ menu: !s.menu })),
      menuKey: (e: KeyboardEvent) => {
        if (e.key === "Escape") closeMenu();
      },
      mnav,
      navLinks,
      panelBy: "app-tab-" + appIx,
      shots,
      shotBy: "shot-tab-" + shotTabIx,
      shotX: shotTabIx * 124,
      shotZoom,
      shotBox,
      shotHi: "shot-hi pointer-events-none absolute left-1 top-1 h-9 rounded-[9px] bg-white hair-sm " + (shotIx < 0 ? "opacity-0" : "opacity-100"),
      shotTabsCls: "shot-tabs max-w-full overflow-x-auto" + (fadeSide ? " fade-" + fadeSide : ""),
      shotTabsScroll: () => this.shotFadeCheck(),
      shotTitle: SHOT_NOTES[shotScr][0],
      shotNote: SHOT_NOTES[shotScr][1],
      stageCls: "shot-stage" + (narrow ? " is-narrow" : ""),
      swipeCls: narrow ? "m-0 text-[12.5px] text-faint" : "hidden",
      frameSrc: st.frameOn ? st.frameSrc : undefined,
      rootCls,
      motionOpts,
      toggleTheme: () => this.setTheme(dark ? "light" : "dark", true),
      themeAria: dark ? "Switch to light mode" : "Switch to dark mode",
      detectNote,
      detectDot,
      faqs,
      liveResult: showToast && !open ? SLOTS[fired].done : open && hover >= 0 ? SLOTS[hover].name : "",
      copyAria: copied ? "Command copied" : "Copy install command",
      leads,
      labels,
      hovering: part >= 0,
      activePart,
      down,
      move,
      up,
      cancel,
      key,
      slots,
      ringCls,
      hubCls,
      hintCls,
      toastCls,
      overlayCls,
      ringState,
      stateDot,
      ox: st.ox ?? 0,
      oy: st.oy ?? 0,
      px: st.px ?? 0,
      py: st.py ?? 0,
      lineOpacity: open && hover >= 0 ? 1 : 0,
      hoverDeg: st.wedgeDeg ?? 0,
      wedgeOpacity: open && hover >= 0 ? 1 : 0,
      hubName: open ? (hover >= 0 ? SLOTS[hover].name : "Move to pick") : "",
      result: fired >= 0 ? SLOTS[fired].done : "",
      swatchCls: fired === 2 ? "h-3.5 w-3.5 rounded-full bg-accent ring-1 ring-white/30" : "hidden",
      levels,
      legend,
      amp: [0.06, 0.45, 0.75, 1][level],
      waveCls: ticks % 2 ? "g-wave-a" : "g-wave-b",
      miniCls: ticks % 2 ? "g-shake-a" : "g-shake-b",
      numCls: ticks % 2 ? "g-num-a" : "g-num-b",
      tickLabel: level === 0 ? "Off" : String(ticks).padStart(3, "0") + " ticks",
      vibrateNote: st.canVibrate ? "Your phone buzzes with each tick, too." : "Open this page on a phone to feel each tick.",
      apps,
      rows,
      rowsCls,
      hiY: appIx * 52,
      current: { name: current.name, desk: current.desk },
      mk,
      machines,
      cloudPulse: busy ? "g-pulse absolute inset-0 rounded-[8px] bg-accent" : "hidden",
      apply,
      applyCls,
      applyLabel,
      applyIcon,
      allDone,
      resetSync: () => this.setState({ sync: SYNC_START }),
      distros,
      distro,
      cmd,
      copied,
      notCopied: !copied,
      copyLabel: copied ? "Copied" : "Copy",
      copy: () => {
        try {
          void navigator.clipboard.writeText(cmd);
        } catch {
          /* no clipboard */
        }
        this.setState({ copied: true });
        this.later(() => this.setState({ copied: false }), 1600);
      },
    };
  }

  render() {
    const v = this.vals();
    return (
      <div id="top" className={v.rootCls}>
      <a href="#main" className="skip-link">Skip to content</a>
      {/* NAV */}
      <header className="g-in sticky top-0 z-40 border-b border-ink/[.06] bg-base/80 backdrop-blur-xl backdrop-saturate-150 pt-[env(safe-area-inset-top)]">
        <span className="g-progress" aria-hidden="true"></span>
        <nav className="mx-auto flex h-14 max-w-[1120px] items-center gap-8 px-5 sm:px-6" aria-label="Main">
          <a href="#top" className="flex items-center gap-2 no-underline" aria-label="HeyMouse home">
            <Mark width={19.1} height={22} />
            <span className="text-[16px] font-semibold tracking-[-0.03em]"><span style={{ fontWeight: '400' }}>hey</span>mouse</span>
          </a>
          <div className="hidden items-center gap-6 text-[13.5px] text-sub md:flex">
            {v.navLinks.map((n, n_i) => (<Fragment key={n_i}>
              <a href={n.href} className={n.cls} aria-current={n.current}>{n.name}</a>
            </Fragment>))}
          </div>
          <div className="ml-auto flex items-center gap-2">
            <span className="tnum hidden items-center gap-1.5 font-mono text-[11.5px] text-faint sm:inline-flex">v{VERSION}{STAGE && <span className="rounded-full bg-accent/10 px-1.5 py-px font-mono text-[9.5px] font-medium uppercase tracking-[0.06em] text-accent-ink">{STAGE}</span>}</span>
            <button type="button" onClick={v.toggleTheme} aria-label={v.themeAria} className="tap grid h-8 w-8 place-items-center rounded-[9px] text-sub transition-colors duration-200 hover:bg-ink/[.05] hover:text-ink">
              <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.6" strokeLinecap="round" strokeLinejoin="round" className="dark:hidden" aria-hidden="true"><path d="M20 14.5A8 8 0 0 1 9.5 4a8 8 0 1 0 10.5 10.5z"></path></svg>
              <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.6" strokeLinecap="round" strokeLinejoin="round" className="hidden dark:block" aria-hidden="true"><circle cx="12" cy="12" r="4"></circle><path d="M12 2v2M12 20v2M4.9 4.9l1.4 1.4M17.7 17.7l1.4 1.4M2 12h2M20 12h2M4.9 19.1l1.4-1.4M17.7 6.3l1.4-1.4"></path></svg>
            </button>
            <span className="hidden h-3.5 w-px bg-ink/10 sm:block" aria-hidden="true"></span>
            <a href="#get" className="tap btn-ink inline-flex h-8 items-center rounded-[9px] bg-ink px-3.5 text-[13px] font-medium text-white no-underline transition-[scale,background-color] duration-200 hover:bg-ink/85 active:scale-[.97]">Install</a>
            <button type="button" onClick={v.toggleMenu} onKeyDown={v.menuKey} aria-expanded={v.menuExp} aria-controls="m-nav" aria-label={v.menuAria} className="m-btn tap grid h-8 w-8 place-items-center rounded-[9px] text-sub transition-colors duration-200 hover:bg-ink/[.05] hover:text-ink md:hidden">
              <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.6" strokeLinecap="round" aria-hidden="true"><path d={v.menuPath}></path></svg>
            </button>
          </div>
        </nav>
        <div id="m-nav" className={v.menuCls} onKeyDown={v.menuKey}>
          {v.mnav.map((m, m_i) => (<Fragment key={m_i}>
            <a href={m.href} onClick={m.go} className="m-link" aria-current={m.current}>{m.name}<svg width="14" height="14" viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round" className="text-faint" aria-hidden="true"><path d="M6 3.5L10.5 8 6 12.5"></path></svg></a>
          </Fragment>))}
        </div>
      </header>

      <main id="main" tabIndex={-1} className="outline-none">
      {/* HERO */}
      <section className="mx-auto max-w-[1120px] px-5 pb-16 pt-16 sm:px-6 sm:pb-20 sm:pt-20 md:pt-28" aria-labelledby="hero-title">
        <div className="flex flex-col items-center text-center">
          <p className="g-fade m-0 inline-flex items-center gap-2 rounded-full bg-white py-1 pl-1 pr-3 text-[12.5px] text-sub hair-sm" style={{ animationDelay: '.05s' }}>
            <span className="rounded-full bg-canvas px-2 py-0.5 font-mono text-[11px] text-ink">New</span>
            Haptic feedback, on Linux
          </p>
          <h1 id="hero-title" className="g-rise m-0 mt-7 max-w-[820px] text-[clamp(40px,6.4vw,80px)] font-[560] leading-[1] tracking-[-0.047em]" style={{ animationDelay: '.12s' }}>The mouse app Linux&nbsp;never&nbsp;had.</h1>
          <p className="g-rise m-0 mt-6 max-w-[520px] text-[16px] leading-[1.6] text-sub sm:text-[17.5px]" style={{ animationDelay: '.2s' }}>Set every button the way you like. Feel each click through the thumb pad. Give every app its own setup, switched for you.</p>
          <div className="g-fade mt-9 flex flex-wrap items-center justify-center gap-2.5" style={{ animationDelay: '.28s' }}>
            <a href="#get" className="btn-ink group inline-flex h-11 items-center gap-2 rounded-[11px] bg-ink px-5 text-[14.5px] font-medium text-white no-underline transition-[scale,background-color] duration-200 hover:bg-ink/85 active:scale-[.97]">
              Install for Linux
              <svg width="14" height="14" viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="1.6" strokeLinecap="round" strokeLinejoin="round" className="transition-transform duration-300 group-hover:translate-y-[2px]" aria-hidden="true"><path d="M8 3v9M4 8.5l4 4 4-4"></path></svg>
            </a>
            <a href={REPO} className="group inline-flex h-11 items-center gap-2 rounded-[11px] px-4 text-[14.5px] font-medium text-sub no-underline transition-colors duration-200 hover:bg-ink/[.04] hover:text-ink">
              View on GitHub
              <svg width="12" height="12" viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="1.6" strokeLinecap="round" strokeLinejoin="round" className="transition-transform duration-300 group-hover:-translate-y-0.5 group-hover:translate-x-0.5" aria-hidden="true"><path d="M5 11l6-6M6 5h5v5"></path></svg>
            </a>
          </div>
          <p className="g-fade m-0 mt-5 flex flex-wrap items-center justify-center gap-x-2.5 gap-y-1 text-[12.5px] text-faint" style={{ animationDelay: '.34s' }}><span>Free to try</span><span className="h-0.5 w-0.5 rounded-full bg-faint" aria-hidden="true"></span><span>Works with Logitech mice</span><span className="h-0.5 w-0.5 rounded-full bg-faint" aria-hidden="true"></span><span>Wayland and X11</span></p>
        </div>

        {/* product stage */}
        <div className={"hero-stage g-mouse relative mx-auto mt-12 max-w-[880px] sm:mt-16 hp-" + v.activePart} style={{ animationDelay: '.3s' }}>
          <svg viewBox="0 0 880 520" className="block h-auto w-full overflow-visible" aria-hidden="true">
            <defs><filter id="hero-blur" x="-50%" y="-200%" width="200%" height="500%"><feGaussianBlur stdDeviation="12"></feGaussianBlur></filter></defs>
            <ellipse cx="440" cy="496" rx="160" ry="13" fill="#000000" opacity=".14" filter="url(#hero-blur)" className="g-shadow"></ellipse>
          </svg>
          {/* The dots, leader lines and labels float with the mouse, so each dot
              stays on its button. */}
          <div className={"g-float pointer-events-none absolute inset-0 will-change-transform" + (v.hovering ? " [animation-play-state:paused]" : "")}>
            <div className="g-buzz absolute inset-0 dark:brightness-[.9]">
              <svg viewBox="0 0 880 520" className="block h-full w-full overflow-visible" role="img" aria-label="Drawing of the mouse from above, with its buttons labelled">
                <g transform="translate(260 20) scale(.9)">
                  <g dangerouslySetInnerHTML={{ __html: HERO_MOUSE }} />
                </g>
              </svg>
            </div>
            <svg viewBox="0 0 880 520" className="pointer-events-none absolute inset-0 hidden h-full w-full overflow-visible text-ink md:block" aria-hidden="true">
              <g fill="none">
                {v.leads.map((l, i) => (
                  <g key={i}>
                    <path d={l.d} stroke="currentColor" strokeWidth="1" vectorEffect="non-scaling-stroke" className={l.cls}></path>
                    <g className={l.ring}><circle cx={l.x} cy={l.y} r="9" fill="#FF5A1F" className="g-dot"></circle></g>
                    <circle cx={l.x} cy={l.y} r="3.5" stroke="currentColor" className="fill-white" strokeWidth="1.5" vectorEffect="non-scaling-stroke"></circle>
                  </g>
                ))}
              </g>
            </svg>
            <div className="pointer-events-none absolute inset-0 hidden md:block">
              {v.labels.map((b, b_i) => (<Fragment key={b_i}>
                <button type="button" onMouseEnter={b.enter} onMouseLeave={b.leave} onFocus={b.enter} onBlur={b.leave} className={b.cls} style={b.pos}>
                  <span className="block text-[13.5px] font-medium tracking-[-0.01em]">{b.name}</span>
                  <span className="mt-0.5 block text-[12.5px] leading-[1.45] text-sub">{b.note}</span>
                </button>
              </Fragment>))}
            </div>
          </div>
        </div>

        <ul className="m-0 mt-6 grid list-none grid-cols-1 gap-px overflow-hidden rounded-[14px] bg-ink/[.07] p-0 hair-sm sm:grid-cols-2 md:hidden">
          {v.labels.map((b, b_i) => (<Fragment key={b_i}>
            <li className={b.mcls}><span className={b.mdot} aria-hidden="true"></span><span className="min-w-0"><span className="block text-[14px] font-medium tracking-[-0.01em]">{b.name}</span><span className="mt-0.5 block text-[13px] leading-[1.45] text-sub">{b.note}</span></span></li>
          </Fragment>))}
        </ul>

        <div className="g-reveal mt-16 grid grid-cols-1 border-y border-ink/[.07] md:grid-cols-12" aria-label="Where HeyMouse works">
          <div className="py-5 md:col-span-5 md:border-r md:border-ink/[.07] md:pr-6">
            <p className="m-0 font-mono text-[11px] uppercase tracking-[0.08em] text-faint">Runs on</p>
            <ul className="m-0 mt-2.5 flex list-none flex-wrap gap-x-4 gap-y-1 p-0 text-[14.5px] font-medium tracking-[-0.01em]">
              <li>GNOME</li>
              <li>KDE Plasma</li>
              <li>Cinnamon</li>
              <li>Xfce</li>
              <li>MATE</li>
            </ul>
            <p className="m-0 mt-2 text-[12.5px] text-faint">GNOME 42 to 50 on Wayland or X11, the others on X11</p>
          </div>
          <div className="border-t border-ink/[.07] py-5 md:col-span-4 md:border-r md:border-t-0 md:px-6">
            <p className="m-0 font-mono text-[11px] uppercase tracking-[0.08em] text-faint">Mice</p>
            <ul className="m-0 mt-2.5 flex list-none flex-wrap gap-x-4 gap-y-1 p-0 text-[14.5px] font-medium tracking-[-0.01em]">
              <li>MX Master 4</li>
              <li>MX Master 3</li>
            </ul>
            <p className="m-0 mt-2 text-[12.5px] text-faint">Plus other Logitech mice on Bolt, Unifying or Bluetooth</p>
          </div>
          <div className="border-t border-ink/[.07] py-5 md:col-span-3 md:border-t-0 md:pl-6">
            <p className="m-0 font-mono text-[11px] uppercase tracking-[0.08em] text-faint">Source code</p>
            <a href={REPO} className="tap u-line group mt-2.5 inline-flex items-center gap-1.5 text-[14.5px] font-medium tracking-[-0.01em] no-underline">Code on GitHub<svg width="12" height="12" viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="1.6" strokeLinecap="round" strokeLinejoin="round" className="transition-transform duration-300 group-hover:-translate-y-0.5 group-hover:translate-x-0.5" aria-hidden="true"><path d="M5 11l6-6M6 5h5v5"></path></svg></a>
            <p className="m-0 mt-2 text-[12.5px] text-faint">{RELEASE ? (STAGE || "Stable") + ", v" + VERSION : "First release coming soon"}</p>
          </div>
        </div>
      </section>

      {/* APP PREVIEW: the real settings app, built in demo mode (app-preview/) */}
      <section id="preview" className="mx-auto max-w-[1120px] scroll-mt-16 px-5 py-20 sm:px-6 sm:py-24 md:py-32" aria-labelledby="preview-title">
        <div className="g-reveal grid grid-cols-1 gap-6 md:grid-cols-12">
          <div className="md:col-span-6">
            <p className="m-0 flex items-center gap-3 font-mono text-[11.5px] uppercase tracking-[0.08em] text-faint"><span className="tnum text-ink">01</span><span className="h-px w-6 bg-ink/15" aria-hidden="true"></span>The app</p>
            <h2 id="preview-title" className="m-0 mt-5 text-[clamp(30px,4.2vw,50px)] font-[560] leading-[1.05] tracking-[-0.042em]">Your whole mouse in one window. <span className="text-mute">Go on, click around.</span></h2>
          </div>
          <p className="m-0 self-end max-w-[440px] text-[16px] leading-[1.65] text-sub md:col-span-5 md:col-start-8">Pick a button and give it a job. Set the scroll, the haptics and a profile for each app. The window below is the real HeyMouse app with a pretend MX Master 4, so everything in it responds.</p>
        </div>

        <div className="g-reveal mt-10 sm:mt-12">
          <div className="shot-row">
            <div id="shot-tabs" className={v.shotTabsCls} onScroll={v.shotTabsScroll}>
              <div className="relative inline-flex rounded-[11px] bg-ink/[.04] p-1" role="tablist" aria-label="Pick a screen">
                <span className={v.shotHi} style={{ transform: `translateX(${v.shotX}px)` }} aria-hidden="true"></span>
                {v.shots.map((t, t_i) => (<Fragment key={t_i}>
                  <button type="button" role="tab" id={t.id} tabIndex={t.tab} aria-controls="shot-panel" aria-selected={t.pressed} onClick={t.pick} onKeyDown={t.key} className={t.cls}>
                    <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.6" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true"><path d={t.d}></path></svg>
                    <span>{t.name}</span>
                    {t.soon && <span className="rounded-full bg-ink/[.06] px-1.5 py-px font-mono text-[9.5px] uppercase tracking-[0.06em] text-faint">Soon</span>}
                  </button>
                </Fragment>))}
              </div>
            </div>
            <p className="m-0 hidden items-center gap-2 text-[12.5px] text-faint sm:flex"><span className="relative grid place-items-center" style={{ width: '8px', height: '8px' }} aria-hidden="true"><span className="g-pulse absolute inset-0 rounded-full bg-accent"></span><span className="relative h-1.5 w-1.5 rounded-full bg-accent"></span></span>Live preview, try any control</p>
          </div>

          <div className="relative mt-4 overflow-hidden rounded-[22px] bg-canvas hair" role="tabpanel" id="shot-panel" aria-labelledby={v.shotBy}>
            <span className="fine-grid pointer-events-none absolute inset-0" aria-hidden="true"></span>
            <div id="shot-stage" className={v.stageCls}>
              <div className="shot-zoom" style={v.shotBox}>
                <iframe ref={this.frame} src={v.frameSrc} title="HeyMouse settings app, live preview" loading="lazy" className="shot-frame" style={v.shotZoom} tabIndex={0}></iframe>
              </div>
            </div>
          </div>

          <div className="shot-row shot-cap mt-4 px-1">
            <p className="m-0 max-w-[520px] text-[14px] leading-[1.55] text-sub" aria-live="polite"><span className="font-medium text-ink">{v.shotTitle}.</span> {v.shotNote}</p>
            <p className={v.swipeCls}>Half size on phones: swipe sideways to see it all, or try it on a laptop.</p>
          </div>
        </div>
      </section>

      {/* ACTION RING */}
      <section id="ring" className="cv mx-auto max-w-[1120px] scroll-mt-16 px-5 py-20 sm:px-6 sm:py-24 md:py-32" aria-labelledby="ring-title">
        <div className="g-reveal grid grid-cols-1 gap-6 md:grid-cols-12">
          <div className="md:col-span-6">
            <p className="m-0 flex items-center gap-3 font-mono text-[11.5px] uppercase tracking-[0.08em] text-faint"><span className="tnum text-ink">02</span><span className="h-px w-6 bg-ink/15" aria-hidden="true"></span>Action ring</p>
            <h2 id="ring-title" className="m-0 mt-5 text-[clamp(30px,4.2vw,50px)] font-[560] leading-[1.05] tracking-[-0.042em]">Hold, flick, let go. <span className="text-mute">Without looking.</span></h2>
          </div>
          <p className="m-0 self-end max-w-[440px] text-[16px] leading-[1.65] text-sub md:col-span-5 md:col-start-8">Hold the thumb pad and eight shortcuts open around your pointer. Move toward one and release. A soft tick under your thumb marks every step.</p>
        </div>

        <div className="g-reveal mt-10 grid sm:mt-12 grid-cols-1 gap-3 md:grid-cols-12">
          <div className="relative overflow-hidden rounded-[22px] bg-canvas hair md:col-span-8">
            <span className="fine-grid pointer-events-none absolute inset-0" aria-hidden="true"></span>
            <button type="button" className="relative block h-[460px] w-full touch-none sm:h-[520px] select-none text-left outline-none focus-visible:shadow-[inset_0_0_0_2px_rgb(var(--c-ink)/.55)]" onPointerDown={v.down} onPointerMove={v.move} onPointerUp={v.up} onPointerCancel={v.cancel} onKeyDown={v.key} aria-label="Press and hold, like the thumb pad: action ring demo. Move toward an action, then let go. With a keyboard, press Enter, use the arrow keys, then Enter again.">
              <span className="pointer-events-none absolute left-5 top-4 flex items-center gap-2 text-[12.5px] text-sub" aria-hidden="true"><span className={v.stateDot}></span>{v.ringState}</span>
              <span className="pointer-events-none absolute right-5 top-4 hidden items-center gap-1.5 text-[12px] text-faint sm:flex" aria-hidden="true"><kbd className="rounded-[5px] bg-white px-1.5 py-[1px] font-mono text-[10.5px] text-sub shadow-[0_0_0_1px_rgb(var(--c-ink)/.1),0_1px_0_rgba(11,11,12,.12)]">Enter</kbd><span>to try with keys</span></span>

              <span className={v.hintCls} aria-hidden="true">
                <span className="relative grid h-16 w-16 place-items-center">
                  <span className="g-press absolute inset-0 rounded-full bg-ink/10"></span>
                  <span className="g-press absolute inset-0 rounded-full bg-ink/10" style={{ animationDelay: '1s' }}></span>
                  <span className="relative h-3 w-3 rounded-full bg-ink shadow-[0_0_0_4px_rgb(var(--c-canvas)),0_0_0_5px_rgb(var(--c-ink)/.1)]"></span>
                </span>
                <span className="mt-6 text-[17px] font-medium tracking-[-0.02em]">Press and hold</span>
                <span className="mt-1.5 text-[13.5px] text-sub">Anywhere here, like the thumb pad</span>
                <span className="mt-1 text-[12.5px] text-faint sm:hidden">Drag toward an action, then lift</span>
              </span>

              <svg className="pointer-events-none absolute inset-0 h-full w-full" aria-hidden="true">
                <line x1={v.ox} y1={v.oy} x2={v.px} y2={v.py} stroke="currentColor" strokeOpacity=".35" strokeWidth="1" strokeDasharray="2 4" strokeLinecap="round" opacity={v.lineOpacity}></line>
              </svg>

              <span className="pointer-events-none absolute h-0 w-0" style={{ left: `${v.ox}px`, top: `${v.oy}px` }} aria-hidden="true">
                <span className={v.ringCls}>
                  <span className="absolute left-1/2 top-1/2 h-[300px] w-[300px] -translate-x-1/2 -translate-y-1/2 rounded-full bg-white/70 shadow-[0_0_0_1px_rgb(var(--c-ink)/.06),0_30px_60px_-24px_rgba(11,11,12,.25)] backdrop-blur-md"></span>
                  <span className="absolute left-1/2 top-1/2 h-[300px] w-[300px] transition-[transform,opacity] duration-300 ease-[cubic-bezier(.3,1.4,.5,1)]" style={{ transform: `translate(-50%, -50%) rotate(${v.hoverDeg}deg)`, opacity: `${v.wedgeOpacity}` }}>
                    <span className="absolute left-1/2 top-[3px] h-[3px] w-8 -translate-x-1/2 rounded-full bg-accent"></span>
                  </span>
                  {v.slots.map((s, s_i) => (<Fragment key={s_i}>
                    <span className={s.cls} style={{ left: `${s.x}px`, top: `${s.y}px`, transitionDelay: `${s.delay}ms` }}>
                      <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round"><path d={s.d}></path></svg>
                    </span>
                  </Fragment>))}
                  <span className={v.hubCls}>
                    <span className="block text-[12.5px] font-medium leading-tight tracking-[-0.01em]">{v.hubName}</span>
                  </span>
                </span>
              </span>

              <span className={v.overlayCls} aria-hidden="true"></span>

              <span className={v.toastCls} aria-hidden="true">
                <svg width="14" height="14" viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true"><path d="M3.5 8.5l3 3 6-7"></path></svg>
                <span className="text-[13.5px] font-medium">{v.result}</span>
                <span className={v.swatchCls} aria-hidden="true"></span>
              </span>
            </button>
            <span className="sr-only" role="status" aria-live="polite">{v.liveResult}</span>
          </div>

          <aside className="flex flex-col gap-3 md:col-span-4">
            <div className="flex-1 rounded-[22px] bg-white p-5 hair">
              <p className="m-0 text-[14px] font-medium">On your ring</p>
              <ul className="m-0 mt-3 grid list-none grid-cols-2 gap-x-3 p-0 md:grid-cols-1 lg:grid-cols-2">
                {v.legend.map((g, g_i) => (<Fragment key={g_i}>
                  <li className={g.cls}>
                    <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.6" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true"><path d={g.d}></path></svg>
                    <span className="truncate">{g.name}</span>
                    <span className={g.dot} aria-hidden="true"></span>
                  </li>
                </Fragment>))}
              </ul>
              <p className="m-0 mt-3 border-t border-ink/[.06] pt-3 text-[12.5px] leading-[1.5] text-sub">Swap in any action or command.</p>
            </div>
          </aside>
        </div>
      </section>

      {/* PER-APP */}
      <section id="profiles" className="cv mx-auto max-w-[1120px] scroll-mt-16 px-5 py-20 sm:px-6 sm:py-24 md:py-32" aria-labelledby="prof-title">
        <div className="g-reveal grid grid-cols-1 gap-6 md:grid-cols-12">
          <div className="md:col-span-6">
            <p className="m-0 flex items-center gap-3 font-mono text-[11.5px] uppercase tracking-[0.08em] text-faint"><span className="tnum text-ink">03</span><span className="h-px w-6 bg-ink/15" aria-hidden="true"></span>Per-app buttons</p>
            <h2 id="prof-title" className="m-0 mt-5 text-[clamp(30px,4.2vw,50px)] font-[560] leading-[1.05] tracking-[-0.042em]">Every app gets its own mouse. <span className="text-mute">Automatically.</span></h2>
          </div>
          <p className="m-0 self-end max-w-[440px] text-[16px] leading-[1.65] text-sub md:col-span-5 md:col-start-8">HeyMouse notices which app is in front and switches your buttons to match. Zoom in GIMP, change tabs in your editor, orbit in Blender.</p>
        </div>

        <div className="g-reveal mt-10 grid sm:mt-12 grid-cols-1 overflow-hidden rounded-[22px] bg-white hair md:grid-cols-12">
          <div className="border-b border-ink/[.06] bg-canvas/60 p-2 md:col-span-4 md:border-b-0 md:border-r">
            <div className="relative flex flex-col" role="tablist" aria-label="Pick an app">
              <span className="pointer-events-none absolute inset-x-0 top-0 h-[52px] rounded-[13px] bg-white hair-sm transition-transform duration-500 ease-[cubic-bezier(.3,1.2,.4,1)]" style={{ transform: `translateY(${v.hiY}px)` }} aria-hidden="true"></span>
              {v.apps.map((a, a_i) => (<Fragment key={a_i}>
                <button type="button" role="tab" id={a.id} tabIndex={a.tab} aria-controls="app-panel" onClick={a.pick} onKeyDown={a.key} aria-selected={a.pressed} className={a.cls}>
                  <span className={a.badge}>{a.mono}</span>
                  <span className="text-[14.5px] font-medium tracking-[-0.01em]">{a.name}</span>
                  <span className="ml-auto font-mono text-[11px] uppercase tracking-[0.06em] text-faint">{a.hint}</span>
                </button>
              </Fragment>))}
            </div>
          </div>
          <div className="grid grid-cols-1 md:col-span-8 lg:grid-cols-[200px_1fr]" role="tabpanel" id="app-panel" aria-labelledby={v.panelBy}>
            <div className="hidden place-items-center border-r border-ink/[.06] lg:grid">
              <svg viewBox="0 0 400 540" className="h-[260px] w-auto text-ink dark:brightness-[.9]" aria-hidden="true">
      <g dangerouslySetInnerHTML={{ __html: PROFILE_MOUSE }} />
                <g fontFamily="Geist Mono, monospace" fontSize="20" fontWeight="500" textAnchor="middle">
                  <path d="M59 224L119 241" fill="none" stroke="currentColor" strokeOpacity=".28" strokeWidth="1" vectorEffect="non-scaling-stroke"></path><circle cx="119" cy="241" r="5" stroke="currentColor" strokeOpacity=".5" className="fill-white" strokeWidth="1" vectorEffect="non-scaling-stroke"></circle>
                  <g><circle cx="42" cy="224" r="17" stroke="currentColor" strokeOpacity=".18" strokeWidth="1.5" className={v.mk[0].c}></circle><text x="42" y="231" className={v.mk[0].t}>1</text></g>
                  <path d="M59 274L99 286" fill="none" stroke="currentColor" strokeOpacity=".28" strokeWidth="1" vectorEffect="non-scaling-stroke"></path><circle cx="99" cy="286" r="5" stroke="currentColor" strokeOpacity=".5" className="fill-white" strokeWidth="1" vectorEffect="non-scaling-stroke"></circle>
                  <g><circle cx="42" cy="274" r="17" stroke="currentColor" strokeOpacity=".18" strokeWidth="1.5" className={v.mk[1].c}></circle><text x="42" y="281" className={v.mk[1].t}>2</text></g>
                  <path d="M59 324L80 311" fill="none" stroke="currentColor" strokeOpacity=".28" strokeWidth="1" vectorEffect="non-scaling-stroke"></path><circle cx="80" cy="311" r="5" stroke="currentColor" strokeOpacity=".5" className="fill-white" strokeWidth="1" vectorEffect="non-scaling-stroke"></circle>
                  <g><circle cx="42" cy="324" r="17" stroke="currentColor" strokeOpacity=".18" strokeWidth="1.5" className={v.mk[2].c}></circle><text x="42" y="331" className={v.mk[2].t}>3</text></g>
                  <g><circle cx="72" cy="424" r="17" stroke="currentColor" strokeOpacity=".18" strokeWidth="1.5" className={v.mk[3].c}></circle><text x="72" y="431" className={v.mk[3].t}>4</text></g>
                </g>
              </svg>
            </div>
            <div className="p-5 sm:p-8">
              <div className="flex items-center justify-between gap-3">
                <p className="m-0 flex items-center gap-2 text-[12.5px] text-sub"><span className="relative inline-flex h-1.5 w-1.5"><span className="g-pulse absolute inset-0 rounded-full bg-accent"></span><span className="relative inline-flex h-1.5 w-1.5 rounded-full bg-accent"></span></span>Switched by itself</p>
                <p className="m-0 rounded-full bg-canvas px-2.5 py-1 text-[12px] text-sub">{v.current.desk}</p>
              </div>
              <p className="m-0 mt-5 text-[24px] font-[560] tracking-[-0.03em] sm:text-[26px]">In {v.current.name}</p>
              <ul className={v.rowsCls}>
                {v.rows.map((r, r_i) => (<Fragment key={r_i}>
                  <li className={r.cls} onMouseEnter={r.enter} onMouseLeave={r.leave}>
                    <span className={r.badge}>{r.n}</span>
                    <span className="flex min-w-0 flex-col sm:flex-row sm:items-center sm:gap-4">
                      <span className="text-[12.5px] text-sub sm:w-[118px] sm:shrink-0 sm:text-[13.5px]">{r.control}</span>
                      <span className="text-[14.5px] font-medium tracking-[-0.01em]">{r.action}</span>
                    </span>
                  </li>
                </Fragment>))}
              </ul>
            </div>
          </div>
        </div>
      </section>

      {/* DETAILS: haptics + sync */}
      <section id="details" className="cv mx-auto max-w-[1120px] scroll-mt-16 px-5 py-20 sm:px-6 sm:py-24 md:py-32" aria-labelledby="details-title">
        <div className="g-reveal grid grid-cols-1 gap-6 md:grid-cols-12">
          <div className="md:col-span-6">
            <p className="m-0 flex items-center gap-3 font-mono text-[11.5px] uppercase tracking-[0.08em] text-faint"><span className="tnum text-ink">04</span><span className="h-px w-6 bg-ink/15" aria-hidden="true"></span>Details</p>
            <h2 id="details-title" className="m-0 mt-5 text-[clamp(30px,4.2vw,50px)] font-[560] leading-[1.05] tracking-[-0.042em]">Feel every click. <span className="text-mute">Soon, take it everywhere.</span></h2>
          </div>
          <p className="m-0 self-end max-w-[440px] text-[16px] leading-[1.65] text-sub md:col-span-5 md:col-start-8">Two quiet things that make HeyMouse yours: a soft tick under your thumb today, and, coming soon, the same setup on every computer you use.</p>
        </div>
        <div className="g-reveal mt-10 grid grid-cols-1 gap-3 sm:mt-12 md:grid-cols-2">
            <div className="flex flex-col rounded-[22px] bg-white p-5 hair sm:p-6">
              <div className="flex items-center justify-between">
                <p className="m-0 text-[15px] font-medium tracking-[-0.01em]">Haptic clicks</p>
                <p className="tnum m-0 font-mono text-[12px] text-faint"><span className={v.numCls}>{v.tickLabel}</span></p>
              </div>
              <p className="m-0 mt-1.5 max-w-[360px] text-[13.5px] leading-[1.55] text-sub">A soft tick under your thumb for every step of the ring. Pick how strong it feels.</p>
              <div className="mt-5 grid grid-cols-4 gap-0.5 rounded-[11px] bg-canvas p-0.5" role="group" aria-label="Haptic strength">
                {v.levels.map((l, l_i) => (<Fragment key={l_i}>
                  <button type="button" onClick={l.pick} aria-pressed={l.pressed} className={l.cls}>{l.name}</button>
                </Fragment>))}
              </div>
              <div className="mt-4 flex items-center gap-4 rounded-[14px] bg-canvas px-4 py-3">
                <div className={v.miniCls} aria-hidden="true">
                  <svg viewBox="0 0 400 540" className="h-[58px] w-auto dark:brightness-[.9]">
      <g dangerouslySetInnerHTML={{ __html: MINI_MOUSE }} />
                  </svg>
                </div>
                <svg viewBox="0 0 240 72" className="h-[56px] min-w-0 flex-1" aria-hidden="true">
                  <line x1="0" y1="36" x2="240" y2="36" stroke="currentColor" strokeOpacity=".08"></line>
                  <g style={{ transform: `scaleY(${v.amp})`, transformOrigin: '0 36px', transition: 'transform .35s cubic-bezier(.3,1.3,.5,1)' }}>
                    <path className={v.waveCls} d="M0 36H70C76 36 78 6 84 6S90 66 96 66S102 14 108 14S114 58 120 58S126 22 132 22S138 50 144 50S150 29 156 29S162 42 168 42S174 34 180 34H240" fill="none" stroke="#FF5A1F" strokeWidth="1.6" strokeLinecap="round" strokeLinejoin="round"></path>
                  </g>
                </svg>
              </div>
              <p className="m-0 mt-auto pt-3 text-[12.5px] leading-[1.5] text-sub">{v.vibrateNote}</p>
            </div>
            <div className="flex flex-col rounded-[22px] bg-white p-5 hair sm:p-6">
              <div className="flex items-center justify-between">
                <p className="m-0 flex items-center gap-2 text-[15px] font-medium tracking-[-0.01em]">Sync across computers<span className="rounded-full bg-accent/10 px-2 py-0.5 font-mono text-[10.5px] font-medium uppercase tracking-[0.06em] text-accent-ink">Coming soon</span></p>
                <span className="relative grid h-7 w-7 place-items-center rounded-[8px] bg-ink text-white">
                  <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.7" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true"><path d="M7 18a4 4 0 0 1-.5-8A6 6 0 0 1 18 9a4.5 4.5 0 0 1-.5 9z"></path></svg>
                  <span className={v.cloudPulse} aria-hidden="true"></span>
                </span>
              </div>
              <p className="m-0 mt-1.5 max-w-[360px] text-[13.5px] leading-[1.55] text-sub">Not built yet. When it is, your buttons, ring and app setups will follow you, and a new computer will take one click. Try the idea:</p>
              <ul className="m-0 mt-5 flex list-none flex-col gap-0.5 rounded-[14px] bg-canvas p-1 pl-1">
                {v.machines.map((m, m_i) => (<Fragment key={m_i}>
                  <li className={m.cls}>
                    <span className="grid h-8 w-8 shrink-0 place-items-center rounded-[9px] bg-white text-ink hair-sm">
                      <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true"><path d={m.icon}></path></svg>
                    </span>
                    <span className="flex min-w-0 flex-1 flex-col">
                      <span className="text-[13.5px] font-medium">{m.name}</span>
                      <span className="text-[12px] text-faint">{m.os}</span>
                    </span>
                    <span className="flex shrink-0 items-center gap-2 text-[12.5px]"><span className={m.dot}></span><span className={m.textCls}>{m.status}</span></span>
                    <span className="absolute inset-x-3 bottom-0 h-[2px] overflow-hidden rounded-full" aria-hidden="true"><span className={m.bar}></span></span>
                  </li>
                </Fragment>))}
              </ul>
              <div className="mt-4 flex flex-wrap items-center gap-2">
                <button type="button" onClick={v.apply} className={v.applyCls}>
                  <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.7" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true"><path d={v.applyIcon}></path></svg>
                  {v.applyLabel}
                </button>
                {v.allDone && (<>
                  <button type="button" onClick={v.resetSync} className="tap-h h-10 rounded-[10px] px-3 text-[13px] text-sub transition-colors hover:bg-canvas hover:text-ink">Reset demo</button>
                </>)}
              </div>
            </div>
        </div>

        {/* install */}
        <div id="get" className="g-reveal mt-20 grid scroll-mt-20 grid-cols-1 items-end gap-8 border-t border-ink/[.07] pt-14 sm:mt-24 sm:pt-16 md:mt-32 md:grid-cols-12" aria-labelledby="get-title">
          <div className="md:col-span-5">
            <p className="m-0 flex items-center gap-3 font-mono text-[11.5px] uppercase tracking-[0.08em] text-faint"><span className="tnum text-ink">05</span><span className="h-px w-6 bg-ink/15" aria-hidden="true"></span>Install</p>
            <h2 id="get-title" className="m-0 mt-5 text-[clamp(30px,4.2vw,50px)] font-[560] leading-[1.05] tracking-[-0.042em]">Get HeyMouse.</h2>
            <p className="m-0 mt-4 max-w-[380px] text-[16px] leading-[1.65] text-sub">Download the package for your Linux and install it with one line. HeyMouse finds your mouse on its own.</p>
            <p className="m-0 mt-4 font-mono text-[11.5px] text-faint">64-bit Intel or AMD computer · Ubuntu 22.04 or newer, Debian, Fedora</p>
            {STAGE && (
              <p className="m-0 mt-5 flex max-w-[380px] items-start gap-2.5 text-[13px] leading-[1.6] text-sub">
                <span className="mt-[3px] shrink-0 rounded-full bg-accent/10 px-1.5 py-px font-mono text-[9.5px] font-medium uppercase tracking-[0.06em] text-accent-ink">{STAGE}</span>
                <span>{RELEASE ? "Version " + VERSION + " is a beta." : "The first release, " + VERSION + ", will be a beta."} It works day to day, but expect rough edges. <a href={ISSUES} className="tap u-line text-ink no-underline">Tell us what breaks</a>.</span>
              </p>
            )}
          </div>
          <div className="md:col-span-7">
            <p className="m-0 mb-3 flex items-center gap-2 text-[12.5px] text-sub" aria-live="polite"><span className={v.detectDot} aria-hidden="true"></span>{v.detectNote}</p>
            <div className="no-scrollbar inline-flex max-w-full gap-0.5 overflow-x-auto rounded-[11px] bg-canvas p-0.5" role="group" aria-label="Choose your Linux">
              {v.distros.map((d, d_i) => (<Fragment key={d_i}>
                <button type="button" onClick={d.pick} aria-pressed={d.pressed} className={d.cls}>{d.name}</button>
              </Fragment>))}
            </div>
            <div className="mt-3 flex items-center gap-3 rounded-[14px] bg-ink py-2 pl-4 pr-2 text-white shadow-[inset_0_1px_0_rgba(255,255,255,.08),0_20px_40px_-20px_rgba(0,0,0,.5)] sm:pl-5">
              <code className="no-scrollbar min-w-0 flex-1 py-2 font-mono text-[13px] leading-[1.6] [overflow-wrap:anywhere] sm:text-[14px] lg:overflow-x-auto lg:whitespace-nowrap lg:py-0 lg:leading-[2.6]"><span className="select-none text-white/35">$ </span>{v.cmd}</code>
              <button type="button" onClick={v.copy} aria-label={v.copyAria} className="tap-h inline-flex h-9 shrink-0 items-center gap-1.5 rounded-[9px] bg-white/10 px-3 text-[12.5px] font-medium text-white transition-[background-color,scale] duration-200 hover:bg-white/[.16] active:scale-[.96] focus-visible:shadow-[0_0_0_2px_rgb(var(--c-base))]">
                {v.copied && (<>
                  <svg width="13" height="13" viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true"><path d="M3.5 8.5l3 3 6-7" pathLength="1" className="g-check"></path></svg>
                </>)}
                {v.notCopied && (<>
                  <svg width="13" height="13" viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="1.4" strokeLinejoin="round" aria-hidden="true"><rect x="5.5" y="5.5" width="8" height="8" rx="2"></rect><path d="M10.5 3.5v-.5a1.5 1.5 0 0 0-1.5-1.5h-5A1.5 1.5 0 0 0 2.5 3v5A1.5 1.5 0 0 0 4 9.5h.5"></path></svg>
                </>)}
                {v.copyLabel}
              </button>
            </div>
            <p className="m-0 mt-3 text-[12.5px] leading-[1.55] text-sub">
              {v.distro.file && v.distro.url ? (
                <>First download <a href={v.distro.url} className="tap u-line font-mono text-[12px] text-ink no-underline">{v.distro.file}</a> from the <a href={RELEASES} className="tap u-line text-ink no-underline">{RELEASE?.tag} release</a>, then run this in the folder you saved it to.</>
              ) : v.distro.file ? (
                <>The first release is coming soon. Once it&rsquo;s out, download <span className="font-mono text-[12px] text-ink">{v.distro.file}</span> from the <a href={RELEASES} className="tap u-line text-ink no-underline">releases page</a> and run this in the folder you saved it to.</>
              ) : (
                <>There&rsquo;s no package for other Linux yet. Clone the code, then follow the build steps in <a href={CONTRIBUTING} className="tap u-line text-ink no-underline">CONTRIBUTING.md</a>.</>
              )}
            </p>
          </div>
        </div>
      </section>

      {/* FAQ */}
      <section id="faq" className="cv mx-auto max-w-[1120px] scroll-mt-16 px-5 py-20 sm:px-6 sm:py-24 md:pb-32 md:pt-8" aria-labelledby="faq-title">
        <div className="g-reveal grid grid-cols-1 gap-8 md:grid-cols-12">
          <div className="md:col-span-4">
            <p className="m-0 flex items-center gap-3 font-mono text-[11.5px] uppercase tracking-[0.08em] text-faint"><span className="tnum text-ink">06</span><span className="h-px w-6 bg-ink/15" aria-hidden="true"></span>Questions</p>
            <h2 id="faq-title" className="m-0 mt-5 text-[clamp(30px,4.2vw,50px)] font-[560] leading-[1.05] tracking-[-0.042em]">Good to know.</h2>
            <p className="m-0 mt-4 max-w-[300px] text-[14.5px] leading-[1.6] text-sub">Something else on your mind? Ask on <a href={ISSUES} className="tap u-line text-ink no-underline">GitHub</a>.</p>
          </div>
          <div className="border-t border-ink/[.07] md:col-span-7 md:col-start-6">
            {v.faqs.map((q, q_i) => (<Fragment key={q_i}>
              <div className="border-b border-ink/[.07]">
                <h3 className="m-0 text-[15.5px] font-medium tracking-[-0.01em]">
                  <button type="button" id={q.bid} aria-expanded={q.exp} aria-controls={q.pid} onClick={q.toggle} className="group flex w-full items-center justify-between gap-6 rounded-[8px] py-5 text-left">
                    <span>{q.q}</span>
                    <span className={q.icon} aria-hidden="true"><svg width="12" height="12" viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="1.6" strokeLinecap="round"><path d="M8 3v10M3 8h10"></path></svg></span>
                  </button>
                </h3>
                <div id={q.pid} role="region" aria-labelledby={q.bid} className={q.wrap}>
                  <div className="min-h-0 overflow-hidden"><p className="m-0 max-w-[560px] pb-6 pr-12 text-[14.5px] leading-[1.65] text-sub">{q.a}</p></div>
                </div>
              </div>
            </Fragment>))}
          </div>
        </div>
      </section>
      </main>

      <footer className="mx-auto max-w-[1120px] px-5 pb-[max(2.5rem,env(safe-area-inset-bottom))] sm:px-6">
        <div className="flex flex-col gap-6 border-t border-ink/[.07] pt-8 md:flex-row md:items-end md:justify-between">
          <div>
            <a href="#top" className="flex items-center gap-2 no-underline" aria-label="HeyMouse home">
              <Mark width={17.3} height={20} />
              <span className="text-[15px] font-semibold tracking-[-0.03em]"><span style={{ fontWeight: '400' }}>hey</span>mouse</span>
            </a>
            <p className="m-0 mt-3 max-w-[560px] text-[12px] leading-[1.6] text-faint"><span className="tnum font-mono">© 2026</span> · HeyMouse is an independent project and is not affiliated with Logitech. Logitech and its product names are trademarks of their owners.</p>
          </div>
          <div className="flex flex-wrap items-center gap-x-5 gap-y-4 text-[13px] text-sub">
            <div className="flex items-center gap-2">
              <span className="text-[12px] text-faint">Motion</span>
              <div className="inline-flex gap-0.5 rounded-[9px] bg-canvas p-0.5" role="group" aria-label="Motion">
                {v.motionOpts.map((o, o_i) => (<Fragment key={o_i}>
                  <button type="button" onClick={o.pick} aria-pressed={o.pressed} className={o.cls}>{o.name}</button>
                </Fragment>))}
              </div>
            </div>
            <a href={ISSUES} className="tap u-line no-underline transition-colors hover:text-ink">Help</a>
            <a href={RELEASE_LIST} className="tap u-line no-underline transition-colors hover:text-ink">What&rsquo;s new</a>
            <a href="#top" className="tap u-line group inline-flex items-center gap-1 no-underline transition-colors hover:text-ink">Back to top<svg width="12" height="12" viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="1.6" strokeLinecap="round" strokeLinejoin="round" className="transition-transform duration-300 group-hover:-translate-y-0.5" aria-hidden="true"><path d="M8 13V3M4 7l4-4 4 4"></path></svg></a>
          </div>
        </div>
      </footer>
      </div>
    );
  }
}
