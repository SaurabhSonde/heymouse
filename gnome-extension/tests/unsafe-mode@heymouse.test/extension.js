// Test helper only. Turns on GNOME Shell's unsafe mode so the headless
// test can call the Screenshot D-Bus method. Never ship or install this.
import {Extension} from 'resource:///org/gnome/shell/extensions/extension.js';

export default class UnsafeMode extends Extension {
    enable() {
        global.context.unsafe_mode = true;
    }

    disable() {
        global.context.unsafe_mode = false;
    }
}
