#!/usr/bin/env -S gjs -m
// A stand-in for heymoused in the headless test: owns app.heymouse.Daemon1,
// logs every ReportFocus call to stdout, answers GetActiveProfile, and
// sends ring signals when the test asks through `Emit(name, json)`.
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';

const XML = `<node><interface name="app.heymouse.Daemon1">
  <method name="ReportFocus"><arg type="s" direction="in"/><arg type="s" direction="in"/><arg type="s" direction="in"/></method>
  <method name="GetActiveProfile"><arg type="s" direction="out"/><arg type="s" direction="out"/></method>
  <method name="Emit"><arg type="s" direction="in"/><arg type="s" direction="in"/></method>
  <signal name="ShowRing"><arg type="as"/></signal>
  <signal name="HighlightRingSlot"><arg type="i"/></signal>
  <method name="RingPick"><arg type="i" direction="in"/></method>
  <method name="RingHover"><arg type="i" direction="in"/></method>
  <signal name="PinRing"/>
  <signal name="HideRing"/>
  <signal name="Overview"><arg type="b"/></signal>
</interface></node>`;

const loop = new GLib.MainLoop(null, false);
let exported;
const impl = {
    ReportFocus(source, appId, site) {
        print(`focus ${source} ${JSON.stringify(appId)} ${JSON.stringify(site)}`);
    },
    GetActiveProfile() {
        return ['term', 'Terminal'];
    },
    RingPick(slot) {
        print(`pick ${slot}`);
    },
    RingHover(slot) {
        print(`hover ${slot}`);
    },
    Emit(name, json) {
        const sig = {ShowRing: '(as)', HighlightRingSlot: '(i)', PinRing: null, HideRing: null, Overview: '(b)'}[name];
        const body = sig ? new GLib.Variant(sig, JSON.parse(json)) : null;
        exported.emit_signal(name, body);
    },
};
exported = Gio.DBusExportedObject.wrapJSObject(XML, impl);
exported.export(Gio.DBus.session, '/app/heymouse/Daemon1');
Gio.bus_own_name(Gio.BusType.SESSION, 'app.heymouse.Daemon1', Gio.BusNameOwnerFlags.DO_NOT_QUEUE,
    null, () => print('owned'), () => {
        print('name lost');
        loop.quit();
    });
loop.run();
