#!/usr/bin/env python3
"""Screenshots of the built landing page in a real browser engine (WebKitGTK).

Serves site/dist on a local port, opens it in a WebKit2 WebView inside a
Gtk window, clicks through the page with JavaScript, checks what changed and
saves full-page PNGs. Every request the page makes is logged; any that goes
to another host fails the run.

Needs python3 with PyGObject, Gtk 3 and WebKit2 4.1, and a display:

    xvfb-run -a -s "-screen 0 1920x1200x24" python3 site/scripts/shots.py [out-dir]

Options: --dist DIR (default site/dist), --only NAME (run scenarios whose
name contains NAME).
"""
import argparse
import functools
import http.server
import json
import os
import socketserver
import sys
import threading
import urllib.parse

import gi

gi.require_version("Gtk", "3.0")
gi.require_version("WebKit2", "4.1")
import cairo  # noqa: E402
from gi.repository import GLib, Gtk, WebKit2  # noqa: E402

HERE = os.path.dirname(os.path.abspath(__file__))

# Shots of a whole page can't scroll, so scroll-linked reveals and skipped
# off-screen sections would show blank: this makes everything paint at rest.
SHOT_CSS = (
    ".g-reveal{animation:none!important;opacity:1!important;transform:none!important;filter:none!important}"
    ".cv{content-visibility:visible!important}"
    ".g-progress{display:none!important}"
)
INJECT_CSS = (
    "(()=>{let s=document.getElementById('shot-css');if(!s){s=document.createElement('style');"
    "s.id='shot-css';document.head.appendChild(s);}s.textContent=%s;})()" % json.dumps(SHOT_CSS)
)


class Quiet(http.server.SimpleHTTPRequestHandler):
    def log_message(self, *a):
        pass


def serve(root):
    handler = functools.partial(Quiet, directory=root)
    srv = socketserver.ThreadingTCPServer(("127.0.0.1", 0), handler)
    srv.daemon_threads = True
    threading.Thread(target=srv.serve_forever, daemon=True).start()
    return srv


class Runner:
    def __init__(self, base, out):
        self.base = base
        self.out = out
        self.host = urllib.parse.urlparse(base).netloc
        self.failures = []
        self.requests = set()
        self.win = Gtk.Window()
        self.win.set_default_size(1440, 900)
        ctx = WebKit2.WebContext.get_default()
        self.view = WebKit2.WebView.new_with_context(ctx)
        settings = self.view.get_settings()
        settings.set_enable_developer_extras(False)
        settings.set_javascript_can_access_clipboard(True)
        self.view.connect("resource-load-started", self.on_resource)
        self.view.connect("load-changed", self.on_load)
        self.win.add(self.view)
        self.win.show_all()
        self._load_done = None
        self.loop = GLib.MainLoop()

    # --- plumbing: each step is a generator yielding until its callback --------------
    def on_resource(self, _view, _resource, request):
        uri = request.get_uri()
        self.requests.add(uri)

    def on_load(self, _view, event):
        if event == WebKit2.LoadEvent.FINISHED and self._load_done:
            cb, self._load_done = self._load_done, None
            GLib.timeout_add(50, lambda: (cb(), False)[1])

    def run(self, scenarios):
        self.gen = self._all(scenarios)
        GLib.idle_add(self._step, None)
        self.loop.run()

    def _step(self, value):
        try:
            kind, arg = self.gen.send(value)
        except StopIteration:
            self.loop.quit()
            return False
        if kind == "load":
            self._load_done = lambda: self._step(None)
            self.view.load_uri(arg)
        elif kind == "wait":
            GLib.timeout_add(arg, lambda: (self._step(None), False)[1])
        elif kind == "js":
            self.view.evaluate_javascript(arg, -1, None, None, None, self._js_done)
        elif kind == "size":
            w, h = arg
            self.win.resize(w, h)
            self.view.set_size_request(w, h)
            GLib.timeout_add(400, lambda: (self._step(None), False)[1])
        elif kind == "snap":
            region = WebKit2.SnapshotRegion.FULL_DOCUMENT if arg else WebKit2.SnapshotRegion.VISIBLE
            self.view.get_snapshot(region, WebKit2.SnapshotOptions.NONE, None, self._snap_done)
        return False

    def _js_done(self, view, res):
        try:
            v = view.evaluate_javascript_finish(res)
            out = v.to_string() if v is not None else None
        except GLib.Error as e:
            out = "JS ERROR: " + e.message
        self._step(out)

    def _snap_done(self, view, res):
        try:
            surface = view.get_snapshot_finish(res)
        except GLib.Error as e:
            print("snapshot failed:", e.message)
            surface = None
        self._step(surface)

    # --- helpers used by scenarios -----------------------------------------------------
    def check(self, name, ok, detail=""):
        print(("  ok   " if ok else "  FAIL ") + name + (f" ({detail})" if detail else ""))
        if not ok:
            self.failures.append(name)

    def save(self, surface, name, crop=None):
        path = os.path.join(self.out, name + ".png")
        if crop:
            x, y, w, h = [int(round(v)) for v in crop]
            sw, sh = surface.get_width(), surface.get_height()
            x, y = max(0, x), max(0, y)
            w, h = min(w, sw - x), min(h, sh - y)
            sub = cairo.ImageSurface(cairo.FORMAT_ARGB32, w, h)
            cr = cairo.Context(sub)
            cr.set_source_surface(surface, -x, -y)
            cr.paint()
            surface = sub
        surface.write_to_png(path)
        print("  shot", path)

    def _all(self, scenarios):
        for name, fn in scenarios:
            print(name)
            yield from fn(self)


# --- scenario building blocks (generators) --------------------------------------------
def js(code):
    """Runs code; its value comes back JSON-encoded."""
    return ("js", "JSON.stringify((()=>{%s})())" % code)


def open_page(r, width, height=900, theme="light", motion="full", query=""):
    yield ("size", (width, height))
    yield ("load", r.base + "index.html" + query)
    yield ("js", "localStorage.clear();localStorage.setItem('heymouse-theme',%s);localStorage.setItem('heymouse-motion',%s);1"
           % (json.dumps(theme), json.dumps(motion)))
    yield ("load", r.base + "index.html" + query)
    yield ("js", INJECT_CSS + ";1")
    yield ("wait", 1800)  # entrance motion


def scroll_through(r):
    """Scrolls to the bottom and back, so lazy parts (the preview iframe) load."""
    h = json.loads((yield js("return document.documentElement.scrollHeight")))
    y = 0
    while y < h:
        yield js("window.scrollTo(0,%d);return 1" % y)
        yield ("wait", 120)
        y += 700
    yield js("document.getElementById('preview').scrollIntoView();return 1")
    yield ("wait", 2500)  # the app preview loads and draws
    yield js("window.scrollTo(0,0);return 1")
    yield ("wait", 600)


def rect(sel, pad=24):
    return js(
        "const e=document.querySelector(%s);if(!e)return null;const b=e.getBoundingClientRect();"
        "return [b.left-%d,b.top+scrollY-%d,b.width+%d,b.height+%d]" % (json.dumps(sel), pad, pad, 2 * pad, 2 * pad)
    )


def shot_el(r, sel, name, pad=24):
    box = json.loads((yield rect(sel, pad)))
    surface = yield ("snap", True)
    if box is None:
        r.check("element " + sel + " exists", False)
        return
    r.save(surface, name, box)


def click(sel, index=0):
    return js(
        "const e=document.querySelectorAll(%s)[%d];if(!e)return false;e.click();return true" % (json.dumps(sel), index)
    )


def frame_state():
    """What the preview iframe shows: its top bar title and theme."""
    return js(
        "const f=document.querySelector('iframe.shot-frame');const d=f&&f.contentDocument;"
        "if(!d||!d.body)return null;const h=d.querySelector('main h1, main h2');"
        "return {src:f.getAttribute('src'),title:h?h.textContent.trim():null,"
        "dark:d.documentElement.classList.contains('dark'),calm:d.documentElement.classList.contains('calm'),"
        "text:d.body.innerText.slice(0,400)}"
    )


# --- scenarios -------------------------------------------------------------------------
def full_pages(r):
    for width in (1440, 1024, 768, 390):
        for theme in ("light", "dark"):
            yield from open_page(r, width, theme=theme)
            yield from scroll_through(r)
            st = json.loads((yield js(
                "return {dark:document.documentElement.classList.contains('dark'),"
                "root:document.querySelector('.g-root').classList.contains('dark'),"
                "overflow:document.documentElement.scrollWidth-innerWidth}")))
            r.check(f"{width} {theme}: theme applied", st["dark"] == (theme == "dark") and st["root"] == (theme == "dark"))
            r.check(f"{width} {theme}: no sideways overflow", st["overflow"] <= 0, "%spx" % st["overflow"])
            fs = json.loads((yield frame_state()))
            r.check(f"{width} {theme}: preview loaded in {theme}", bool(fs) and fs["dark"] == (theme == "dark"), json.dumps(fs and fs.get("title")))
            surface = yield ("snap", True)
            r.save(surface, f"{width}-{theme}-full")


def theme_toggle(r):
    yield from open_page(r, 1440, theme="light")
    yield click('header button[aria-label^="Switch to"]')
    yield ("wait", 500)
    st = json.loads((yield js("return [document.documentElement.classList.contains('dark'),localStorage.getItem('heymouse-theme')]")))
    r.check("toggle turns the page dark and saves it", st == [True, "dark"], json.dumps(st))
    yield ("load", r.base + "index.html")
    yield ("wait", 800)
    st = json.loads((yield js("return [document.documentElement.classList.contains('dark'),document.querySelector('.g-root').classList.contains('dark')]")))
    r.check("dark mode is still on after a reload", st == [True, True], json.dumps(st))
    surface = yield ("snap", False)
    r.save(surface, "interact-theme-dark-after-reload")
    yield click('header button[aria-label^="Switch to"]')
    yield ("wait", 500)
    st = json.loads((yield js("return [document.documentElement.classList.contains('dark'),localStorage.getItem('heymouse-theme')]")))
    r.check("toggle back to light", st == [False, "light"], json.dumps(st))


def calm(r):
    yield from open_page(r, 1440, theme="light")
    yield js("document.getElementById('preview').scrollIntoView();return 1")
    yield ("wait", 2500)
    yield click('footer [aria-label="Motion"] button', 1)
    yield ("wait", 600)
    st = json.loads((yield js("return [document.documentElement.classList.contains('calm'),document.querySelector('.g-root').classList.contains('calm'),localStorage.getItem('heymouse-motion')]")))
    r.check("Calm turns motion off and saves it", st == [True, True, "calm"], json.dumps(st))
    fs = json.loads((yield frame_state()))
    r.check("Calm reaches the preview", bool(fs) and fs["calm"], json.dumps(fs and fs["calm"]))
    yield from shot_el(r, "footer", "interact-calm-footer", 8)
    yield click('footer [aria-label="Motion"] button', 0)
    yield ("wait", 400)
    fs = json.loads((yield frame_state()))
    r.check("Full motion reaches the preview", bool(fs) and not fs["calm"])


def mobile_menu(r):
    for theme in ("light", "dark"):
        yield from open_page(r, 390, 844, theme=theme)
        yield click(".m-btn")
        yield ("wait", 300)
        st = json.loads((yield js("const n=document.getElementById('m-nav');return [n.classList.contains('is-open'),getComputedStyle(n).display,document.querySelector('.m-btn').getAttribute('aria-expanded')]")))
        r.check(f"menu opens ({theme})", st == [True, "block", "true"], json.dumps(st))
        surface = yield ("snap", False)
        r.save(surface, f"interact-390-{theme}-menu-open")
        yield click("#m-nav a", 3)
        yield ("wait", 900)
        st = json.loads((yield js("return [document.getElementById('m-nav').classList.contains('is-open'),Math.round(document.getElementById('get').getBoundingClientRect().top)]")))
        r.check(f"menu link closes the menu and jumps to Install ({theme})", st[0] is False and st[1] < 200, json.dumps(st))


def ring(r):
    yield from open_page(r, 1440, theme="light")
    yield js("document.getElementById('ring').scrollIntoView();return 1")
    yield ("wait", 500)
    pointer = (
        "const b=document.querySelector('#ring button');const r=b.getBoundingClientRect();"
        "const cx=r.left+r.width/2,cy=r.top+r.height/2;"
        "const ev=(t,x,y)=>b.dispatchEvent(new PointerEvent(t,{bubbles:true,cancelable:true,pointerId:1,pointerType:'mouse',isPrimary:true,clientX:x,clientY:y,button:0,buttons:t==='pointerup'?0:1}));"
    )
    yield js(pointer + "ev('pointerdown',cx,cy);return 1")
    yield ("wait", 200)
    yield js(pointer + "ev('pointermove',cx+40,cy);ev('pointermove',cx+90,cy+5);return 1")
    yield ("wait", 700)
    st = json.loads((yield js("return [...document.querySelectorAll('#ring button > span')].map(s=>s.textContent.trim()).filter(Boolean).slice(0,3)")))
    r.check("ring opens and picks the slot to the right", any("Let go to run it" in s for s in st), json.dumps(st))
    yield from shot_el(r, "#ring", "interact-ring-open-hover")
    yield js(pointer + "ev('pointerup',cx+90,cy+5);return 1")
    yield ("wait", 700)
    st = json.loads((yield js("return document.querySelector('#ring [role=status]').textContent")))
    r.check("letting go runs the slot to the right (Show desktop)", st == "Showing the desktop", json.dumps(st))
    yield from shot_el(r, "#ring", "interact-ring-toast")
    # with keys
    yield ("wait", 2400)
    yield js("const b=document.querySelector('#ring button');b.focus();b.dispatchEvent(new KeyboardEvent('keydown',{key:'Enter',bubbles:true}));return 1")
    yield ("wait", 300)
    yield js("const b=document.querySelector('#ring button');b.dispatchEvent(new KeyboardEvent('keydown',{key:'ArrowRight',bubbles:true}));return 1")
    yield ("wait", 600)
    st = json.loads((yield js("return document.querySelector('#ring [role=status]').textContent")))
    r.check("keys move round the ring (Screenshot)", st == "Screenshot", json.dumps(st))
    yield from shot_el(r, "#ring", "interact-ring-keys")
    yield js("const b=document.querySelector('#ring button');b.dispatchEvent(new KeyboardEvent('keydown',{key:'Escape',bubbles:true}));return 1")


def profiles(r):
    for theme in ("light", "dark"):
        yield from open_page(r, 1440, theme=theme)
        yield js("document.getElementById('profiles').scrollIntoView();return 1")
        yield click('#profiles [role="tab"]', 2)
        yield ("wait", 900)
        st = json.loads((yield js("return [document.querySelector('#profiles [aria-selected=true]').textContent,document.querySelector('#app-panel p.text-\\\\[24px\\\\], #app-panel p[class*=\"text-[24px]\"]')?.textContent]")))
        r.check(f"profiles tab picks Blender ({theme})", "Blender" in (st[0] or "") and st[1] == "In Blender", json.dumps(st))
        yield from shot_el(r, "#profiles", f"interact-profiles-blender-{theme}")


def preview_tabs(r):
    names = ["overview", "buttons", "ring", "apps", "sync"]
    titles = {"overview": "Your mouse", "buttons": "Buttons", "ring": "Action ring", "apps": "App profiles", "sync": "Sync"}
    for width, theme in ((1440, "light"), (1440, "dark"), (390, "light")):
        yield from open_page(r, width, 900, theme=theme)
        yield js("document.getElementById('preview').scrollIntoView();return 1")
        yield ("wait", 3000)
        for i, n in enumerate(names):
            if width == 390 and n not in ("overview", "sync"):
                continue
            yield click('#shot-tabs [role="tab"]', i)
            yield ("wait", 900)
            fs = json.loads((yield frame_state()))
            cap = json.loads((yield js("return document.querySelector('#preview [aria-live]').textContent")))
            ok = bool(fs) and fs["title"] == titles[n] and fs["dark"] == (theme == "dark")
            r.check(f"{width} {theme}: tab {n} shows {titles[n]!r}", ok, json.dumps([fs and fs["title"], cap]))
            yield from shot_el(r, "#preview", f"interact-preview-{width}-{theme}-{n}", 0)
        if width == 1440 and theme == "light":
            # a screen picked inside the app moves the caption, and no tab stays lit
            yield js("const d=document.querySelector('iframe.shot-frame').contentDocument;const b=[...d.querySelectorAll('nav button, aside button')].find(x=>/Haptics/.test(x.textContent));b&&b.click();return !!b")
            yield ("wait", 900)
            cap = json.loads((yield js("return document.querySelector('#preview [aria-live]').textContent")))
            r.check("picking Haptics inside the app updates the caption", cap.startswith("Haptics."), json.dumps(cap))
            yield from shot_el(r, "#preview", "interact-preview-1440-light-haptics-from-app", 0)


def install(r):
    for theme in ("light", "dark"):
        yield from open_page(r, 1440, theme=theme)
        yield js("document.getElementById('get').scrollIntoView();return 1")
        for i, want in enumerate(["sudo apt install ./heymouse_", "sudo dnf install ./heymouse-", "git clone https://github.com/SaurabhSonde/heymouse.git"]):
            yield click('#get [aria-label="Choose your Linux"] button', i)
            yield ("wait", 400)
            code = json.loads((yield js("return document.querySelector('#get code').textContent")))
            r.check(f"install tab {i} command ({theme})", want in code, json.dumps(code))
            yield from shot_el(r, "#get", f"interact-install-{i}-{theme}")
        yield click('#get [aria-label="Choose your Linux"] button', 0)
        yield ("wait", 200)
        yield click('#get button[aria-label="Copy install command"]')
        yield ("wait", 300)
        st = json.loads((yield js("return document.querySelector('#get code').parentElement.querySelector('button').textContent.trim()")))
        r.check(f"copy button says Copied ({theme})", st == "Copied", json.dumps(st))
        yield from shot_el(r, "#get", f"interact-install-copied-{theme}")
        yield ("wait", 1800)
        st = json.loads((yield js("return document.querySelector('#get code').parentElement.querySelector('button').textContent.trim()")))
        r.check(f"copy button resets ({theme})", st == "Copy", json.dumps(st))


def faq(r):
    for theme in ("light", "dark"):
        yield from open_page(r, 1440, theme=theme)
        yield js("document.getElementById('faq').scrollIntoView();return 1")
        yield click("#faq h3 button", 3)
        yield ("wait", 600)
        st = json.loads((yield js("return [...document.querySelectorAll('#faq h3 button')].map(b=>b.getAttribute('aria-expanded'))")))
        r.check(f"FAQ opens one answer at a time ({theme})", st == ["false", "false", "false", "true", "false", "false"], json.dumps(st))
        yield from shot_el(r, "#faq", f"interact-faq-{theme}")


def details(r):
    yield from open_page(r, 1440, theme="light")
    yield js("document.getElementById('details').scrollIntoView();return 1")
    yield click('[aria-label="Haptic strength"] button', 3)
    yield ("wait", 300)
    yield js("[...document.querySelectorAll('#details button')].find(b=>/Copy my setup/.test(b.textContent)).click();return 1")
    yield ("wait", 1500)
    yield from shot_el(r, "#details", "interact-details-syncing")
    yield ("wait", 2500)
    st = json.loads((yield js("return [...document.querySelectorAll('#details button')].map(b=>b.textContent.trim())")))
    r.check("sync preview finishes", any("All your computers match" in s for s in st), json.dumps(st))
    yield from shot_el(r, "#details", "interact-details-synced")


def hero_hover(r):
    yield from open_page(r, 1440, theme="light")
    yield js("const b=document.querySelectorAll('.hero-stage button')[5];b.dispatchEvent(new MouseEvent('mouseover',{bubbles:true}));return 1")
    yield ("wait", 700)
    surface = yield ("snap", False)
    r.save(surface, "interact-hero-thumbpad-label")


SCENARIOS = [
    ("full pages", full_pages),
    ("theme toggle", theme_toggle),
    ("calm", calm),
    ("mobile menu", mobile_menu),
    ("ring demo", ring),
    ("per-app profiles", profiles),
    ("app preview tabs", preview_tabs),
    ("install", install),
    ("faq", faq),
    ("haptics and sync", details),
    ("hero labels", hero_hover),
]


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("out", nargs="?", default="site-shots")
    ap.add_argument("--dist", default=os.path.join(HERE, "..", "dist"))
    ap.add_argument("--only", default="")
    a = ap.parse_args()
    os.makedirs(a.out, exist_ok=True)
    srv = serve(os.path.abspath(a.dist))
    base = "http://127.0.0.1:%d/" % srv.server_address[1]
    r = Runner(base, a.out)
    r.run([s for s in SCENARIOS if a.only in s[0]])
    others = sorted(u for u in r.requests if urllib.parse.urlparse(u).netloc not in (r.host, "") and not u.startswith(("data:", "about:", "blob:")))
    print("requests: %d, to other hosts: %d" % (len(r.requests), len(others)))
    for u in others:
        print("  OTHER HOST:", u)
    if others:
        r.failures.append("requests to other hosts")
    print("FAILED: " + ", ".join(r.failures) if r.failures else "all checks passed")
    srv.shutdown()
    sys.exit(1 if r.failures else 0)


if __name__ == "__main__":
    main()
