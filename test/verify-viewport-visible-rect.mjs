#!/usr/bin/env node
import assert from "node:assert/strict";
import { visibleViewOffset } from "../src/viewport-visible-rect.js";

const rect = (left, top, width, height) => ({ left, top, right: left + width, bottom: top + height, width, height });
const offset = visibleViewOffset({
	canvas: rect(0, 0, 1440, 900),
	leftColumn: rect(0, 0, 240, 900),
	rightColumn: rect(1160, 0, 280, 900),
	topbar: rect(0, 0, 1440, 72),
	dock: rect(0, 618, 1440, 282),
}, 16 / 9);

assert.deepEqual(offset, {
	fullWidth: 1440,
	fullHeight: 900,
	x: 20,
	y: 105,
	width: 1440,
	height: 900,
});
assert.equal(visibleViewOffset({
	canvas: rect(0, 0, 100, 100),
	leftColumn: rect(0, 0, 60, 100),
	rightColumn: rect(40, 0, 60, 100),
}, 1), null);

// Wide layout: both panels stand in one column at the right, and the top line is the bar and the view header side by side.
assert.deepEqual(visibleViewOffset({
	canvas: rect(0, 0, 1000, 800),
	leftColumn: rect(764, 0, 236, 270),
	rightColumn: rect(764, 271, 236, 529),
	topbar: rect(0, 0, 340, 30),
	header: rect(340, 0, 423, 30),
	dock: rect(0, 610, 763, 190),
}, 16 / 9), { fullWidth: 1000, fullHeight: 800, x: 118, y: 80, width: 1000, height: 800 });

// Narrow layout (<= 1000px): Details or Outliner docks as a full-width bottom sheet
// above the dock, so the camera centres in the visible upper band rather than clearing its offset.
const narrowDetails = visibleViewOffset({
	canvas: rect(0, 0, 788, 598),
	leftColumn: rect(0, 0, 0, 0),
	rightColumn: rect(3, 256, 782, 167),
	topbar: rect(3, 11, 782, 32),
	dock: rect(3, 427, 782, 168),
}, 788 / 598);
assert.deepEqual(narrowDetails, {
	fullWidth: 788,
	fullHeight: 598,
	x: 0,
	y: 149.5,
	width: 788,
	height: 598,
});

const narrowOutliner = visibleViewOffset({
	canvas: rect(0, 0, 788, 598),
	leftColumn: rect(3, 256, 782, 167),
	rightColumn: rect(0, 0, 0, 0),
	topbar: rect(3, 11, 782, 32),
	dock: rect(3, 427, 782, 168),
}, 788 / 598);
assert.deepEqual(narrowOutliner, narrowDetails);

const smallDetails = visibleViewOffset({
	canvas: rect(0, 0, 640, 480),
	leftColumn: rect(0, 0, 0, 0),
	rightColumn: rect(3, 172, 634, 134),
	topbar: rect(3, 11, 634, 32),
	dock: rect(3, 309, 634, 168),
}, 640 / 480);
assert.deepEqual(smallDetails, {
	fullWidth: 640,
	fullHeight: 480,
	x: 0,
	y: 132.5,
	width: 640,
	height: 480,
});
console.log("PASS viewport visible rectangle");
