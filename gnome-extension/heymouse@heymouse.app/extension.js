// HeyMouse GNOME Shell extension.
//
// Three jobs, all small:
// 1. Tell the HeyMouse service which app is in front, so per-app profiles
//    work on Wayland, where no other program may ask the compositor.
// 2. Draw the action ring at the pointer when the service asks. The ring
//    stays open until a slot is clicked or it is closed, and the extension
//    tells the service which slot was clicked (or that it was closed with
//    nothing picked), and when the pointer moves onto a slot, so the mouse
//    can tick.
// 3. Open or close the window overview when the service asks, for the
//    gesture button's swipe up and down.
//
// It only talks to the HeyMouse service on the session bus
// (app.heymouse.Daemon1). It sends the focused app's id and nothing else:
// no window titles, no contents. It never starts the service itself; when
// the service isn't running it waits and says nothing.

import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import Shell from 'gi://Shell';

import {Extension} from 'resource:///org/gnome/shell/extensions/extension.js';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';

import {appIdFor, ringLabels, slotIndex} from './logic.js';
import {Ring} from './ring.js';

const BUS_NAME = 'app.heymouse.Daemon1';
const OBJECT_PATH = '/app/heymouse/Daemon1';
const INTERFACE = 'app.heymouse.Daemon1';
const SOURCE = 'gnome-shell';
// After the ring lets go of the pointer, wait this long before the service
// runs the pick, so the window underneath has the keyboard again.
const PICK_DELAY_MS = 40;
// While the ring holds the pointer, Shell takes the keyboard focus away
// from the window underneath and gives it back afterwards. That isn't the
// user switching apps, so focus changes aren't reported while the ring is
// up or for this long after it closes; a change still standing then is.
const FOCUS_SETTLE_MS = 300;

export default class HeyMouseExtension extends Extension {
    enable() {
        this._bus = Gio.DBus.session;
        this._serviceUp = false;
        this._lastSent = null;
        this._ring = new Ring();
        // However the ring closes (a pick, Escape, another press, the
        // service going away, the timeout), focus reports start again.
        this._ring.onHidden = () => this._ringClosed();
        this._signalIds = [];
        this._pickId = 0;
        this._ringUp = false;
        this._settleId = 0;
        this._focusWaiting = false;

        this._watchId = Gio.bus_watch_name_on_connection(
            this._bus, BUS_NAME, Gio.BusNameWatcherFlags.NONE,
            () => {
                this._serviceUp = true;
                // A fresh service knows nothing yet: tell it again.
                this._lastSent = null;
                this._reportFocus();
            },
            () => {
                this._serviceUp = false;
                this._ring.hide(false);
            });

        this._focusId = global.display.connect('notify::focus-window',
            () => this._reportFocus());

        const subscribe = (member, handler) => {
            this._signalIds.push(this._bus.signal_subscribe(
                BUS_NAME, INTERFACE, member, OBJECT_PATH, null,
                Gio.DBusSignalFlags.NONE,
                (_conn, _sender, _path, _iface, _member, params) => handler(params)));
        };
        subscribe('ShowRing', params => {
            const [labels] = params.deep_unpack();
            this._showRing(ringLabels(labels));
        });
        subscribe('HighlightRingSlot', params => {
            const [slot] = params.deep_unpack();
            this._ring.highlight(slotIndex(slot));
        });
        subscribe('PinRing', () => this._pinRing());
        // A pinned ring closed from outside (another press) ran nothing.
        subscribe('HideRing', () => this._ring.hide(!this._ring.pinned));
        // Showing an open overview, or hiding a closed one, does nothing,
        // so a swipe down never does anything else.
        subscribe('Overview', params => {
            const [show] = params.deep_unpack();
            if (show)
                Main.overview.show();
            else
                Main.overview.hide();
        });
    }

    disable() {
        // Runs on the lock screen too (the extension is disabled there), so
        // everything it made goes away here.
        if (this._focusId) {
            global.display.disconnect(this._focusId);
            this._focusId = 0;
        }
        for (const id of this._signalIds ?? [])
            this._bus.signal_unsubscribe(id);
        this._signalIds = [];
        if (this._watchId) {
            Gio.bus_unwatch_name(this._watchId);
            this._watchId = 0;
        }
        if (this._pickId) {
            GLib.source_remove(this._pickId);
            this._pickId = 0;
        }
        if (this._settleId) {
            GLib.source_remove(this._settleId);
            this._settleId = 0;
        }
        this._ring?.destroy();
        this._ring = null;
        this._bus = null;
    }

    _focusedAppId() {
        const win = global.display.focus_window;
        if (!win)
            return '';
        const app = Shell.WindowTracker.get_default().get_window_app(win);
        return appIdFor({
            // Windows Shell can't place get a made-up "window:123" app;
            // those ids say nothing, so they're skipped.
            desktopId: app && !app.is_window_backed() ? app.get_id() : null,
            sandboxedId: win.get_sandboxed_app_id?.(),
            gtkAppId: win.get_gtk_application_id?.(),
            wmClass: win.get_wm_class(),
        });
    }

    _reportFocus() {
        if (!this._serviceUp)
            return;
        if (this._ringUp || this._settleId) {
            this._focusWaiting = true;
            return;
        }
        const appId = this._focusedAppId();
        if (appId === this._lastSent)
            return;
        this._lastSent = appId;
        this._call('ReportFocus', new GLib.Variant('(sss)', [SOURCE, appId, '']), null);
    }

    _showRing(labels) {
        // The hub names the profile the ring belongs to. Draw at once and
        // fill the name in when the answer comes.
        this._ringUp = true;
        this._ring.show(labels, '');
        this._call('GetActiveProfile', null, reply => {
            const [, name] = reply.deep_unpack();
            this._ring?.setTitle(name);
        });
    }

    _pinRing() {
        this._ring.pin(
            slot => this._call('RingHover', new GLib.Variant('(i)', [slot]), null),
            slot => {
                if (this._pickId)
                    GLib.source_remove(this._pickId);
                this._pickId = GLib.timeout_add(GLib.PRIORITY_DEFAULT, PICK_DELAY_MS, () => {
                    this._pickId = 0;
                    this._call('RingPick', new GLib.Variant('(i)', [slot]), null);
                    return GLib.SOURCE_REMOVE;
                });
            });
    }

    // The ring is gone: report focus again once Shell has settled it.
    _ringClosed() {
        this._ringUp = false;
        if (this._settleId)
            GLib.source_remove(this._settleId);
        this._settleId = GLib.timeout_add(GLib.PRIORITY_DEFAULT, FOCUS_SETTLE_MS, () => {
            this._settleId = 0;
            if (this._focusWaiting) {
                this._focusWaiting = false;
                this._reportFocus();
            }
            return GLib.SOURCE_REMOVE;
        });
    }

    _call(method, params, onReply) {
        this._bus?.call(BUS_NAME, OBJECT_PATH, INTERFACE, method, params, null,
            Gio.DBusCallFlags.NO_AUTO_START, 2000, null, (conn, res) => {
                try {
                    const reply = conn.call_finish(res);
                    onReply?.(reply);
                } catch (e) {
                    // The service went away or refused; it will be told
                    // again when it comes back.
                    if (method === 'ReportFocus')
                        this._lastSent = null;
                    console.debug(`HeyMouse: ${method} failed: ${e.message}`);
                }
            });
    }
}
