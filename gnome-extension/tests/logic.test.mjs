// Run with: node --test gnome-extension/tests
import {test} from 'node:test';
import assert from 'node:assert/strict';
import {
    DIRECTIONS, slotCentre, placeRing, ringReach, ringLabels, slotIndex, appIdFor, prefersDark, RING,
    pickSlot, slotForKey,
} from '../heymouse@heymouse.app/logic.js';

const near = (a, b) => Math.abs(a - b) < 1e-6;

test('slots go clockwise from the top', () => {
    assert.equal(DIRECTIONS.length, 8);
    const [x0, y0] = slotCentre(0);
    assert.ok(near(x0, 0) && near(y0, -RING.slotRadius));
    const [x2, y2] = slotCentre(2);
    assert.ok(near(x2, RING.slotRadius) && near(y2, 0));
    const [x4, y4] = slotCentre(4, 2);
    assert.ok(near(x4, 0) && near(y4, 2 * RING.slotRadius));
});

test('the side slots reach past the disc', () => {
    const [w, h] = ringReach();
    assert.ok(near(w, RING.slotRadius + RING.slotWidth / 2));
    assert.equal(h, RING.diameter / 2);
    assert.ok(near(ringReach(2)[0], 2 * w));
});

test('the ring stays on screen', () => {
    const reach = [230, 210];
    const area = {x: 0, y: 32, width: 1920, height: 1048};
    assert.deepEqual(placeRing(960, 540, reach, area), [960, 540]);
    assert.deepEqual(placeRing(5, 40, reach, area), [242, 254]);
    assert.deepEqual(placeRing(1915, 1075, reach, area), [1678, 858]);
    // A second monitor to the right.
    assert.deepEqual(placeRing(1930, 500, reach, {x: 1920, y: 0, width: 1280, height: 1024}), [2162, 500]);
    // A screen smaller than the ring: centred on it.
    assert.deepEqual(placeRing(100, 100, reach, {x: 0, y: 0, width: 400, height: 400}), [200, 200]);
});

test('labels are tidied to eight short lines', () => {
    const l = ringLabels(['Activities', ' Copy ', 'a\nb', 'x'.repeat(60)]);
    assert.equal(l.length, 8);
    assert.deepEqual(l.slice(0, 3), ['Activities', 'Copy', 'a b']);
    assert.equal(l[3].length, 40);
    assert.ok(l[3].endsWith('…'));
    assert.deepEqual(l.slice(4), ['', '', '', '']);
    assert.deepEqual(ringLabels(null), ['', '', '', '', '', '', '', '']);
    assert.deepEqual(ringLabels([1, 'ok']).slice(0, 2), ['', 'ok']);
});

test('slot numbers from the service are checked', () => {
    assert.equal(slotIndex(0), 0);
    assert.equal(slotIndex(7), 7);
    assert.equal(slotIndex(8), -1);
    assert.equal(slotIndex(-1), -1);
    assert.equal(slotIndex(2.5), -1);
});

test('app id prefers the desktop file', () => {
    assert.equal(appIdFor({desktopId: 'org.gnome.Terminal.desktop', wmClass: 'Gnome-terminal'}),
        'org.gnome.Terminal.desktop');
    assert.equal(appIdFor({desktopId: null, sandboxedId: 'org.mozilla.firefox'}), 'org.mozilla.firefox');
    assert.equal(appIdFor({desktopId: '', gtkAppId: 'org.gnome.Nautilus'}), 'org.gnome.Nautilus');
    assert.equal(appIdFor({wmClass: 'code'}), 'code');
    assert.equal(appIdFor({}), '');
});

test('dark follows the colour scheme', () => {
    assert.equal(prefersDark('prefer-dark'), true);
    assert.equal(prefersDark('default'), false);
    assert.equal(prefersDark('prefer-light'), false);
});

test('a pinned ring picks the slot the pointer points at', () => {
    for (let i = 0; i < 8; i++) {
        const [x, y] = slotCentre(i);
        assert.equal(pickSlot(x, y), i);
        const [x2, y2] = slotCentre(i, 2);
        assert.equal(pickSlot(x2, y2, -1, 2), i);
    }
});

test('the hub and the space past the ring pick nothing', () => {
    assert.equal(pickSlot(0, 0), -1);
    assert.equal(pickSlot(0, -(RING.hub / 2 - 1)), -1);
    assert.equal(pickSlot(0, -(RING.hub / 2 + 1)), 0);
    assert.equal(pickSlot(600, 0), -1);
    assert.equal(pickSlot(0, -400), -1);
});

test('a lit slot stays lit just past its border', () => {
    const at = deg => [100 * Math.sin(deg * Math.PI / 180), -100 * Math.cos(deg * Math.PI / 180)];
    assert.equal(pickSlot(...at(25)), 1);
    assert.equal(pickSlot(...at(25), 0), 0);
    assert.equal(pickSlot(...at(30), 0), 1);
    // Inside the hub's edge, a lit slot holds a little longer.
    assert.equal(pickSlot(0, -(RING.hub / 2 - 3), 0), 0);
});

test('keys move round the ring', () => {
    assert.equal(slotForKey('Up'), 0);
    assert.equal(slotForKey('Left', 3), 6);
    assert.equal(slotForKey('Tab'), 0);
    assert.equal(slotForKey('Tab', 7), 0);
    assert.equal(slotForKey('BackTab', 0), 7);
    assert.equal(slotForKey('BackTab'), 7);
    assert.equal(slotForKey('a', 2), -1);
});
