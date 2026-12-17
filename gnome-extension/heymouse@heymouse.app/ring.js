// The action ring overlay: eight slots around the pointer, drawn the way
// the HeyMouse app design draws its ring.
//
// Once pinned (the service pins it as the ring button goes down), it takes
// the pointer and keyboard until a choice is made: moving the pointer
// lights a slot, a click on it picks it, and Escape, Cancel or a click
// outside closes the ring with nothing run.

import Clutter from 'gi://Clutter';
import Gio from 'gi://Gio';
import GObject from 'gi://GObject';
import GLib from 'gi://GLib';
import Shell from 'gi://Shell';
import St from 'gi://St';

import * as Main from 'resource:///org/gnome/shell/ui/main.js';

import {
    DIRECTIONS, RING, SIZES, pickSlot, placeRing, prefersDark, ringReach, slotAngle, slotCentre, slotForKey,
} from './logic.js';

// Colours from the app design, as 0..1 RGB.
const ORANGE = [1, 90 / 255, 31 / 255];
const LIGHT = {base: [251, 251, 250], ink: [11, 11, 12]};
const DARK = {base: [20, 20, 22], ink: [242, 242, 240]};
const rgb = c => c.map(v => v / 255);

// If the service goes quiet with the ring up (it crashed mid-press), the
// ring closes by itself after this long.
const STALE_MS = 15000;
// A pinned ring left alone this long closes with nothing run.
const PINNED_MS = 60000;

const HINT_HELD = 'Point and click';

function roundedRect(cr, x, y, w, h, r) {
    r = Math.min(r, w / 2, h / 2);
    cr.newSubPath();
    cr.arc(x + w - r, y + r, r, -Math.PI / 2, 0);
    cr.arc(x + w - r, y + h - r, r, 0, Math.PI / 2);
    cr.arc(x + r, y + h - r, r, Math.PI / 2, Math.PI);
    cr.arc(x + r, y + r, r, Math.PI, 1.5 * Math.PI);
    cr.closePath();
}

// Whether a modal grab got both pointer and keyboard. GNOME 46 to 49
// can say; GNOME 50 dropped Clutter.GrabState and get_seat_state, so
// there the grab is taken as whole (the headless test checks that clicks
// and keys reach the ring on 50).
function grabbedWholeSeat(grab) {
    const all = Clutter.GrabState?.ALL;
    if (all === undefined || typeof grab?.get_seat_state !== 'function')
        return true;
    return grab.get_seat_state() === all;
}

// GNOME 42 to 44 hand the event vfuncs a plain event struct (with x, y
// and keyval fields); 45 and newer hand them a Clutter.Event.
const coordsOf = event => event.get_coords?.() ?? [event.x, event.y];
const keyOf = event => event.get_key_symbol?.() ?? event.keyval;

// A full-screen, invisible actor that holds the grab while the ring is
// pinned and hands its pointer and key events to the ring. It uses the
// event vfuncs, which every GNOME Shell version we support has.
const Catcher = GObject.registerClass(
class HeyMouseRingCatcher extends Clutter.Actor {
    constructor(handlers) {
        super({reactive: true, x: 0, y: 0});
        this._handlers = handlers;
    }

    vfunc_motion_event(event) {
        this._handlers.motion(...coordsOf(event));
        return Clutter.EVENT_STOP;
    }

    // Picks happen on release, so the app underneath never sees half a
    // click.
    vfunc_button_press_event() {
        return Clutter.EVENT_STOP;
    }

    vfunc_button_release_event(event) {
        this._handlers.release(...coordsOf(event));
        return Clutter.EVENT_STOP;
    }

    vfunc_scroll_event() {
        return Clutter.EVENT_STOP;
    }

    vfunc_key_press_event(event) {
        this._handlers.key(keyOf(event));
        return Clutter.EVENT_STOP;
    }
});

export class Ring {
    constructor() {
        this._interface = new Gio.Settings({schema_id: 'org.gnome.desktop.interface'});
        this._labels = ['', '', '', '', '', '', '', ''];
        this._slot = -1;
        this._actor = null;
        this._staleId = 0;
        this._pin = null;
        /** Called whenever the ring closes, however it closes. */
        this.onHidden = null;
    }

    /** Whether the ring is pinned open, waiting for a click. */
    get pinned() {
        return this._pin !== null;
    }

    /** Opens the ring at the pointer with these eight labels. */
    show(labels, title) {
        this._build(labels, title);
        const actor = this._actor;
        const [px, py] = global.get_pointer();
        const monitor = global.display.get_current_monitor();
        const area = Main.layoutManager.getWorkAreaForMonitor(monitor);
        const [cx, cy] = placeRing(px, py, ringReach(this._scale), area, RING.margin * this._scale);
        actor.set_position(cx - this._size / 2, cy - this._size / 2);
        this._centre = [cx, cy];

        Main.layoutManager.uiGroup.set_child_above_sibling(actor, null);
        actor.show();
        actor.remove_all_transitions();
        actor.set({opacity: 0, scale_x: 0.94, scale_y: 0.94});
        actor.ease({
            opacity: 255, scale_x: 1, scale_y: 1,
            duration: 180, mode: Clutter.AnimationMode.EASE_OUT_EXPO,
        });
        this._touch();
    }

    setTitle(title) {
        if (this._title)
            this._title.text = title || 'All apps';
    }

    /**
     * Keeps the open ring up after the button was let go, and takes the
     * pointer and keyboard so a slot can be clicked. `onHover(i)` runs
     * when the pointer moves onto slot `i`. `onDone(i)` runs once, after
     * the ring has let go of the pointer: with the slot picked, or -1 when
     * it closed with nothing picked. Returns false when the ring isn't up
     * or Shell wouldn't hand over the pointer; the ring is then closed and
     * `onDone(-1)` has run.
     */
    pin(onHover, onDone) {
        if (this._pin)
            this._unpin();
        if (!this._actor?.visible) {
            onDone(-1);
            return false;
        }
        let catcher;
        try {
            catcher = new Catcher({
                motion: (x, y) => this._pointAt(x, y),
                release: (x, y) => {
                    this._pointAt(x, y);
                    this._finish(this._slot);
                },
                key: sym => this._key(sym),
            });
            catcher.add_constraint(new Clutter.BindConstraint({
                source: global.stage, coordinate: Clutter.BindCoordinate.SIZE,
            }));
            Main.layoutManager.uiGroup.add_child(catcher);
            Main.layoutManager.uiGroup.set_child_below_sibling(catcher, this._actor);
            const focused = global.display.focus_window;
            const grab = Main.pushModal(catcher, {actionMode: Shell.ActionMode.POPUP});
            this._pin = {catcher, grab, onHover, onDone, focused};
            if (!grabbedWholeSeat(grab)) {
                // Something else holds the pointer (a menu, the lock screen).
                console.warn('HeyMouse: could not take the pointer for the ring');
                this._finish(-1);
                return false;
            }
            // Shell puts the old focus back when the grab ends.
            catcher.grab_key_focus();
        } catch (e) {
            console.error(`HeyMouse: could not keep the ring open: ${e.message}`);
            if (this._pin) {
                this._finish(-1);
            } else {
                catcher?.destroy();
                this.hide(false);
                onDone(-1);
            }
            return false;
        }

        this._showCancel(true);
        // Light whatever the pointer already points at.
        this._pointAt(...global.get_pointer());
        this._touch();
        return true;
    }

    _key(sym) {
        if (sym === Clutter.KEY_Escape) {
            this._finish(-1);
        } else if ([Clutter.KEY_Return, Clutter.KEY_KP_Enter, Clutter.KEY_space].includes(sym)) {
            this._finish(this._slot);
        } else {
            const name = {
                [Clutter.KEY_Up]: 'Up', [Clutter.KEY_Right]: 'Right',
                [Clutter.KEY_Down]: 'Down', [Clutter.KEY_Left]: 'Left',
                [Clutter.KEY_Tab]: 'Tab', [Clutter.KEY_ISO_Left_Tab]: 'BackTab',
            }[sym];
            const i = name ? slotForKey(name, this._slot) : -1;
            if (i >= 0)
                this._light(i);
        }
    }

    _pointAt(x, y) {
        const [cx, cy] = this._centre;
        const inHub = Math.hypot(x - cx, y - cy) < RING.hub / 2 * this._scale;
        if (inHub)
            this._cancel?.add_style_pseudo_class('hover');
        else
            this._cancel?.remove_style_pseudo_class('hover');
        this._light(pickSlot(x - cx, y - cy, this._slot, this._scale));
    }

    _showCancel(pinned) {
        if (!this._hint)
            return;
        this._hint.visible = !pinned;
        this._cancel.visible = pinned;
        this._cancel.remove_style_pseudo_class('hover');
    }

    _light(i) {
        if (i === this._slot)
            return;
        this.highlight(i);
        if (i >= 0)
            this._pin?.onHover(i);
    }

    // Lets go of the pointer and closes the ring, showing `slot` as the
    // one picked, then tells the caller.
    _finish(slot) {
        const pin = this._unpin();
        if (!pin)
            return;
        if (slot !== this._slot)
            this.highlight(slot);
        this.hide(slot >= 0);
        pin.onDone(slot);
    }

    // Drops the grab and the catcher; returns what pin() was given.
    _unpin(restore = true) {
        const pin = this._pin;
        if (!pin)
            return null;
        this._pin = null;
        Main.popModal(pin.grab);
        pin.catcher.destroy();
        this._showCancel(false);
        // Shell gives the keyboard back to the window it took it from. If
        // it didn't, hand it back here, so a picked shortcut reaches that
        // window and the app in front doesn't seem to change.
        const win = pin.focused;
        if (restore && win && !global.display.focus_window && win.get_compositor_private())
            Main.activateWindow(win);
        return pin;
    }

    /** Lights up slot `i`, or none with -1. */
    highlight(i) {
        if (!this._actor?.visible || i === this._slot)
            return;
        this._slot = i;
        this._slots.forEach((s, n) => {
            if (n === i)
                s.add_style_pseudo_class('checked');
            else
                s.remove_style_pseudo_class('checked');
        });
        this._disc.queue_repaint();
        this._touch();
    }

    /**
     * Closes the ring. With `ran`, a lit slot shows for a moment as the
     * one that ran before the ring fades.
     */
    hide(ran) {
        // Closed from outside while pinned (another press, the service
        // went away): the service already knows, so no onDone.
        if (this._unpin())
            ran = false;
        this._clearStale();
        this.onHidden?.();
        const actor = this._actor;
        if (!actor?.visible)
            return;
        const chosen = ran && this._slot >= 0;
        if (chosen)
            this._slots[this._slot].add_style_class_name('heymouse-ring-chosen');
        actor.remove_all_transitions();
        actor.ease({
            opacity: 0, scale_x: 0.98, scale_y: 0.98,
            delay: chosen ? 90 : 0,
            duration: 140, mode: Clutter.AnimationMode.EASE_OUT_QUAD,
            // A new ring may have replaced this one meanwhile.
            onStopped: () => {
                if (this._actor === actor)
                    actor.hide();
            },
        });
        this._slot = -1;
    }

    destroy() {
        // Runs as the screen locks too: leave the focus alone then.
        this._unpin(false);
        this._clearStale();
        this._actor?.destroy();
        this._actor = null;
        this._interface = null;
    }

    _touch() {
        this._clearStale();
        this._staleId = GLib.timeout_add(GLib.PRIORITY_DEFAULT, this._pin ? PINNED_MS : STALE_MS, () => {
            this._staleId = 0;
            if (this._pin)
                this._finish(-1);
            else
                this.hide(false);
            return GLib.SOURCE_REMOVE;
        });
    }

    _clearStale() {
        if (this._staleId) {
            GLib.source_remove(this._staleId);
            this._staleId = 0;
        }
    }

    // Builds the actors fresh each time: it's cheap, and it picks up a
    // change of scale, colour scheme or labels without bookkeeping.
    _build(labels, title) {
        this._unpin();
        this._actor?.destroy();
        this._slot = -1;
        this._labels = labels;
        this._dark = prefersDark(this._interface.get_string('color-scheme'));
        this._scale = St.ThemeContext.get_for_stage(global.stage).scale_factor * SIZES.M;
        const size = Math.round(RING.diameter * this._scale);
        this._size = size;
        const c = size / 2;

        const actor = new St.Widget({
            style_class: `heymouse-ring${this._dark ? ' heymouse-ring-dark' : ''}`,
            layout_manager: new Clutter.FixedLayout(),
            width: size, height: size,
            reactive: false,
            visible: false,
        });
        actor.set_pivot_point(0.5, 0.5);

        // The disc's area reaches past the ring so its shadow has room.
        const pad = Math.round(RING.shadow * this._scale);
        this._disc = new St.DrawingArea({width: size + 2 * pad, height: size + 2 * pad});
        this._disc.set_position(-pad, -pad);
        this._disc.connect('repaint', area => this._paint(area));
        actor.add_child(this._disc);

        this._slots = labels.map((label, i) => {
            const slot = new St.BoxLayout({
                style_class: `heymouse-ring-slot${label ? '' : ' heymouse-ring-empty'}`,
                vertical: true,
                x_align: Clutter.ActorAlign.CENTER,
                y_align: Clutter.ActorAlign.CENTER,
            });
            slot.add_child(new St.Label({style_class: 'heymouse-ring-dir', text: DIRECTIONS[i], x_align: Clutter.ActorAlign.CENTER}));
            const name = new St.Label({style_class: 'heymouse-ring-name', text: label || 'Empty', x_align: Clutter.ActorAlign.CENTER});
            name.clutter_text.ellipsize = 3; // Pango.EllipsizeMode.END
            slot.add_child(name);
            const w = Math.round(RING.slotWidth * this._scale);
            const h = Math.round(RING.slotHeight * this._scale);
            const [dx, dy] = slotCentre(i, this._scale);
            slot.set_size(w, h);
            slot.set_position(Math.round(c + dx - w / 2), Math.round(c + dy - h / 2));
            actor.add_child(slot);
            return slot;
        });

        const hubSize = Math.round(RING.hub * this._scale);
        const hubText = new St.BoxLayout({vertical: true, x_align: Clutter.ActorAlign.CENTER, y_align: Clutter.ActorAlign.CENTER});
        hubText.add_child(new St.Label({style_class: 'heymouse-ring-eyebrow', text: 'Ring for', x_align: Clutter.ActorAlign.CENTER}));
        this._title = new St.Label({style_class: 'heymouse-ring-title', text: title || 'All apps', x_align: Clutter.ActorAlign.CENTER});
        this._title.clutter_text.ellipsize = 3;
        hubText.add_child(this._title);
        this._hint = new St.Label({style_class: 'heymouse-ring-hint', text: HINT_HELD, x_align: Clutter.ActorAlign.CENTER});
        hubText.add_child(this._hint);
        // Shown instead of the hint while pinned. The catcher takes the
        // clicks, so this only looks like a button: a click anywhere in
        // the hub cancels.
        this._cancel = new St.Label({style_class: 'heymouse-ring-cancel', text: 'Cancel', x_align: Clutter.ActorAlign.CENTER, visible: false});
        hubText.add_child(this._cancel);
        const hub = new St.Bin({style_class: 'heymouse-ring-hub', child: hubText});
        hub.set_size(hubSize, hubSize);
        hub.set_position(Math.round(c - hubSize / 2), Math.round(c - hubSize / 2));
        actor.add_child(hub);

        Main.layoutManager.uiGroup.add_child(actor);
        this._actor = actor;
    }

    // The disc, its spokes, the lit sector and the dashed circle round
    // the hub. Slots and hub are widgets on top, styled in stylesheet.css.
    _paint(area) {
        const cr = area.get_context();
        const [w] = area.get_surface_size();
        const k = w / (RING.diameter + 2 * RING.shadow);
        const c = w / 2;
        const {base, ink} = this._dark ? DARK : LIGHT;
        const [br, bg, bb] = rgb(base);
        const [ir, ig, ib] = rgb(ink);
        const disc = RING.disc * k;

        // A soft shadow under the disc, then the disc itself.
        for (let i = 8; i > 0; i--) {
            cr.arc(c, c + 8 * k, disc + i * 2 * k, 0, 2 * Math.PI);
            cr.setSourceRGBA(0, 0, 0, (this._dark ? 0.07 : 0.022) * (1 - i / 9));
            cr.fill();
        }
        cr.arc(c, c, disc, 0, 2 * Math.PI);
        cr.setSourceRGBA(br, bg, bb, 0.98);
        cr.fillPreserve();
        cr.setLineWidth(1 * k);
        cr.setSourceRGBA(ir, ig, ib, this._dark ? 0.12 : 0.08);
        cr.stroke();

        if (this._slot >= 0) {
            const a = slotAngle(this._slot);
            const half = 22.5 * Math.PI / 180;
            const r1 = RING.sectorInner * k, r2 = RING.sectorOuter * k;
            cr.newPath();
            cr.arc(c, c, r2, a - half, a + half);
            cr.arcNegative(c, c, r1, a + half, a - half);
            cr.closePath();
            cr.setSourceRGBA(...ORANGE, this._dark ? 0.16 : 0.09);
            cr.fillPreserve();
            cr.setSourceRGBA(...ORANGE, 0.4);
            cr.setLineWidth(1 * k);
            cr.stroke();
        }

        cr.setLineWidth(1 * k);
        cr.setSourceRGBA(ir, ig, ib, this._dark ? 0.1 : 0.07);
        for (let i = 0; i < 8; i++) {
            const a = slotAngle(i) + 22.5 * Math.PI / 180;
            cr.moveTo(c + RING.spokeInner * k * Math.cos(a), c + RING.spokeInner * k * Math.sin(a));
            cr.lineTo(c + RING.spokeOuter * k * Math.cos(a), c + RING.spokeOuter * k * Math.sin(a));
        }
        cr.stroke();

        cr.setDash([2 * k, 4 * k], 0);
        cr.arc(c, c, RING.hubDash * k, 0, 2 * Math.PI);
        cr.setSourceRGBA(ir, ig, ib, this._dark ? 0.12 : 0.08);
        cr.stroke();
        cr.setDash([], 0);

        // The orange halo round the lit slot (6 px out from its card).
        if (this._slot >= 0) {
            const [dx, dy] = slotCentre(this._slot, k);
            const halo = 6 * k;
            const w2 = RING.slotWidth * k / 2 + halo, h2 = RING.slotHeight * k / 2 + halo;
            roundedRect(cr, c + dx - w2, c + dy - h2, 2 * w2, 2 * h2, 12 * k + halo);
            // Side slots stick out past the disc, so lay the base colour
            // down first; the halo then looks the same over any window.
            cr.setSourceRGB(br, bg, bb);
            cr.fillPreserve();
            cr.setSourceRGBA(...ORANGE, this._dark ? 0.24 : 0.18);
            cr.fill();
        }
        cr.$dispose();
    }
}
