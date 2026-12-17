#!/usr/bin/env python3
"""Photographs card.html (made by card.mjs) at 1200 by 630 in WebKitGTK and
saves it as the site's share image:

    node site/scripts/og/card.mjs
    xvfb-run -a python3 site/scripts/og/og.py

Writes src/app/opengraph-image.png and twitter-image.png. Needs python3 with
PyGObject, Gtk 3, WebKit2 4.1 and pycairo, and a display (or xvfb-run).
"""
import os
import shutil
import sys

import gi

gi.require_version("Gtk", "3.0")
gi.require_version("WebKit2", "4.1")
from gi.repository import GLib, Gtk, WebKit2  # noqa: E402

HERE = os.path.dirname(os.path.abspath(__file__))
APP = os.path.join(HERE, "..", "..", "src", "app")
W, H = 1200, 630


def main():
    win = Gtk.OffscreenWindow()
    view = WebKit2.WebView()
    view.get_settings().set_allow_file_access_from_file_urls(True)
    view.set_size_request(W, H)
    win.add(view)
    win.show_all()
    out = os.path.join(APP, "opengraph-image.png")

    def snap():
        def done(v, res):
            surface = v.get_snapshot_finish(res)
            if surface.get_width() != W or surface.get_height() != H:
                print(f"snapshot is {surface.get_width()}x{surface.get_height()}, not {W}x{H}", file=sys.stderr)
                sys.exit(1)
            surface.write_to_png(out)
            shutil.copyfile(out, os.path.join(APP, "twitter-image.png"))
            print("wrote", out, "and twitter-image.png")
            Gtk.main_quit()
        view.get_snapshot(WebKit2.SnapshotRegion.VISIBLE, WebKit2.SnapshotOptions.NONE, None, done)
        return False

    def loaded(v, ev):
        if ev == WebKit2.LoadEvent.FINISHED:
            # Give the fonts a moment to be applied.
            GLib.timeout_add(800, snap)

    view.connect("load-changed", loaded)
    view.load_uri("file://" + os.path.join(HERE, "card.html"))
    Gtk.main()


if __name__ == "__main__":
    main()
