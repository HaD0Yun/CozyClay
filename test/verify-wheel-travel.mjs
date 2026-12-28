// What a wheel or two fingers mean for a number: the way, the steps and where the fingers have already left.
import assert from "node:assert/strict";
import { createCoast, createStepper, isNotch, pixelsPerStep, wheelDirection } from "../src/wheel-travel.js";

const pad = (deltaY, more = {}) => ({ deltaMode: 0, deltaX: 0, deltaY, wheelDeltaY: -3 * deltaY, ...more });
const notch = (deltaY) => ({ deltaMode: 0, deltaX: 0, deltaY, wheelDeltaY: -1.2 * deltaY });

// Fingers up scroll the page down, on every system; a notched wheel turned away scrolls it up.
assert.equal(wheelDirection(pad(8), true), 1);
assert.equal(wheelDirection(pad(8), false), 1);
assert.equal(wheelDirection(notch(-100), false), 1);
assert.equal(wheelDirection(notch(100), false), -1);
assert.equal(wheelDirection(notch(100), true), 1, "a Mac turns both devices the same way");
assert.equal(wheelDirection({ ...pad(8), webkitDirectionInvertedFromDevice: false }, true), -1, "where the browser says the page does not go with the fingers");
assert.equal(isNotch({ deltaMode: 1, deltaY: 3 }, true), true);
for (const size of [10, 40, 80, 120]) assert.equal(isNotch(pad(size), false), false, `a trackpad's ${size} px`);
assert.equal(isNotch({ deltaMode: 0, deltaY: 33.3, wheelDeltaY: -120 }, false), true, "a wheel set to one line a notch");
// Sideways is not up or down, but Shift turns a Mac's wheel sideways.
assert.equal(wheelDirection(pad(3, { deltaX: 20 }), true), 0);
assert.equal(wheelDirection({ deltaMode: 0, deltaX: 9, deltaY: 0, shiftKey: true }, true), 1);
console.log("PASS up raises a value on a trackpad and on a wheel");

const steps = createStepper(8);
let sum = 0;
for (let i = 0; i < 100; i++) sum += steps.travel(3);
assert.equal(sum, 37, "small moves add up, none is lost");
assert.equal(createStepper(8).travel(-24), -3);
assert.equal(createStepper(8).travel(32, true), 1, "Shift: a quarter as far");
for (const [range, most] of [[20, 24], [100, 8], [360, 2.5], [28000, 2.5], [1, 24]]) assert.equal(pixelsPerStep(range), most);
console.log("PASS every range is one or two swipes long");

function counted(sizes) {
	const coast = createCoast();
	return sizes.filter((size) => !coast(size));
}
const swipe = [4, 14, 30, 44, 52, 50, 47], fade = Array.from({ length: 50 }, (_, i) => Math.max(1, Math.round(44 * 0.92 ** i)));
const all = [...swipe, ...fade], total = (list) => list.reduce((a, b) => a + b, 0);
assert.ok(total(counted(all)) < total(swipe) + 0.45 * total(fade), "most of the fade after a swipe is left out");
assert.deepEqual(counted([...all, 6, 20, 34]).slice(-2), [20, 34], "the next swipe counts at once");
const slow = [1, 2, 2, 3, 2, 2, 1, 1, 2, 1, 1, 1, 1, 1, 2, 1, 1];
assert.deepEqual(counted(slow), slow, "a slow careful move counts to the last pixel");
assert.deepEqual(counted(Array(40).fill(20)), Array(40).fill(20), "so does an even one");
console.log("PASS a value stops when the fingers leave");
