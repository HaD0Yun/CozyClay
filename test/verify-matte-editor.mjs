#!/usr/bin/env node
// The matte editor, driven in Node with a fake canvas, pointer and decoder.
// Every pixel claim is read from what the fake display context was asked to
// draw, so the test proves what the user would see, not the editor's own state.
// The picture is a red block on a grey wall: its right mask is exactly known.
import { MATTE_HISTORY, MATTE_PURPLE, MAX_ZOOM, createMatteEditor } from "../src/matte-editor.js";

if (typeof globalThis.ImageData === "undefined") {
	globalThis.ImageData = class {
		constructor(data, width, height) {
			this.data = data;
			this.width = width;
			this.height = height ?? data.length / 4 / width;
		}
	};
}
if (typeof globalThis.Blob === "undefined") {
	globalThis.Blob = class {
		constructor(parts) {
			this.parts = parts;
		}
	};
}

let failures = 0;
const expect = (name, condition, detail = "") => {
	console.log(`${condition ? "PASS" : "FAIL"} ${name}${condition ? "" : ` — ${detail}`}`);
	if (!condition) failures += 1;
};

const WIDTH = 40;
const HEIGHT = 60;
const SUBJECT = [205, 55, 45];
const WALL = [188, 190, 186];
const GROUND = [20, 24, 25];
const inSubject = (x, y) => x >= 12 && x <= 27 && y >= 20 && y <= 45;

const source = new Uint8ClampedArray(WIDTH * HEIGHT * 4);
for (let y = 0; y < HEIGHT; y += 1) {
	for (let x = 0; x < WIDTH; x += 1) {
		source.set([...(inSubject(x, y) ? SUBJECT : WALL), 255], (y * WIDTH + x) * 4);
	}
}
const pictureAt = (x, y) => [...source.subarray((y * WIDTH + x) * 4, (y * WIDTH + x) * 4 + 3)];

// The display: a fill starts a frame, a nine-argument drawImage copies the
// drawn surface's held image data into it by nearest pixel, clipped.
let frame = null;
const display = {
	fillStyle: "",
	imageSmoothingEnabled: true,
	fillRect(x, y, width, height) {
		const data = new Uint8ClampedArray(width * height * 3);
		for (let i = 0; i < width * height; i += 1) data.set(GROUND, i * 3);
		frame = { width, height, data };
	},
	drawImage(image, sx, sy, sw, sh, dx, dy, dw, dh) {
		const held = image?.held;
		if (!held || !frame || dh === undefined) return;
		const x0 = Math.max(0, Math.floor(dx));
		const y0 = Math.max(0, Math.floor(dy));
		const x1 = Math.min(frame.width, Math.ceil(dx + dw));
		const y1 = Math.min(frame.height, Math.ceil(dy + dh));
		for (let y = y0; y < y1; y += 1) {
			const v = Math.floor(sy + ((y + 0.5 - dy) * sh) / dh);
			if (v < 0 || v >= held.height) continue;
			for (let x = x0; x < x1; x += 1) {
				const u = Math.floor(sx + ((x + 0.5 - dx) * sw) / dw);
				if (u < 0 || u >= held.width) continue;
				const from = (v * held.width + u) * 4;
				frame.data.set(held.data.subarray(from, from + 3), (y * frame.width + x) * 3);
			}
		}
	},
};

let box = { left: 0, top: 0, width: WIDTH, height: HEIGHT };
const handlers = new Map();
const canvas = {
	width: 300,
	height: 150,
	getBoundingClientRect: () => ({ ...box }),
	getContext: () => display,
	addEventListener: (type, handler) => handlers.set(type, handler),
	removeEventListener: (type) => handlers.delete(type),
	setPointerCapture() {},
	releasePointerCapture() {},
	hasPointerCapture: () => false,
};

function makeCanvas() {
	const surface = { held: null };
	surface.getContext = () => ({
		drawImage() {},
		getImageData: () => ({ data: new Uint8ClampedArray(source), width: WIDTH, height: HEIGHT }),
		putImageData(image) {
			surface.held = image;
		},
	});
	return surface;
}

const createBitmap = async () => ({ width: WIDTH, height: HEIGHT, close() {} });
const asset = { type: "image/png", bytes: new ArrayBuffer(4) };

let stats = null;
const editor = createMatteEditor(canvas, { onChange: (next) => { stats = next; }, createBitmap, makeCanvas });
await editor.load(asset);

const send = (type, x, y, extra = {}) => handlers.get(type)?.({ clientX: x, clientY: y, pointerId: 1, preventDefault() {}, ...extra });
const click = (x, y) => {
	send("pointerdown", x, y);
	send("pointerup", x, y);
};
const frameAt = (x, y) => (frame ? [...frame.data.subarray((y * frame.width + x) * 3, (y * frame.width + x) * 3 + 3)] : [-1, -1, -1]);
const near = (a, b) => a.every((value, c) => Math.abs(value - b[c]) <= 3);
const violet = (colour) => colour.map((value, c) => value * 0.38 + MATTE_PURPLE[c] * 0.62);
const plain = (x, y, px = x, py = y) => near(frameAt(x, y), pictureAt(px, py));
const purple = (x, y, px = x, py = y) => near(frameAt(x, y), violet(pictureAt(px, py)));
const ground = (x, y) => near(frameAt(x, y), GROUND);
const show = (x, y) => `(${x}, ${y}) = ${frameAt(x, y).join(",")}`;
const sum = (mask) => mask.reduce((total, value) => total + value, 0);

expect("load gives a frame of the picture's size", frame?.width === WIDTH && frame?.height === HEIGHT,
	`frame ${frame?.width}x${frame?.height}`);
expect("the editor opens on the untouched picture", plain(1, 1) && plain(20, 30) && plain(38, 58) && stats.painted === 0,
	`${show(1, 1)} ${show(20, 30)} painted ${stats.painted}`);
expect("nothing marked gives no options and no paint", editor.options() === null && editor.hasPaint() === false);

editor.setBrush(4);
send("pointerdown", 4, 4);
send("pointermove", 4, 8);
const during = stats.painted;
expect("a stroke shows violet under the brush while the button is down", purple(4, 4) && plain(30, 30),
	`${show(4, 4)} ${show(30, 30)}`);
send("pointerup", 4, 8);
expect("release grows the stroke over the whole wall", stats.painted > during * 5 && purple(36, 2) && purple(2, 56),
	`painted ${during} -> ${stats.painted}, ${show(36, 2)} ${show(2, 56)}`);
expect("the growth stops at the subject", plain(20, 30) && plain(14, 22), `${show(20, 30)} ${show(14, 22)}`);
expect("coverage is the wall's share", stats.coverage > 0.5 && stats.coverage < 0.95, `coverage ${stats.coverage}`);

editor.setMode("erase");
click(4, 4);
expect("one eraser click gives the whole wall back", stats.painted === 0 && plain(4, 4) && plain(36, 2) && plain(2, 56),
	`painted ${stats.painted}, ${show(4, 4)} ${show(36, 2)}`);
editor.setMode("paint");
click(4, 4);
const wall = stats.painted;
editor.setMode("erase");
click(20, 30);
expect("the eraser never reaches outside what was marked", stats.painted === wall && plain(20, 30),
	`painted ${wall} -> ${stats.painted}, ${show(20, 30)}`);
editor.setMode("paint");

editor.clear();
expect("clear removes every mark", stats.painted === 0 && plain(1, 1) && plain(20, 30), `painted ${stats.painted}`);

const found = editor.autoDetect(0.18);
expect("autoDetect marks the wall and keeps the subject", found > 0 && purple(1, 1) && purple(38, 58) && plain(20, 30),
	`found ${found}, ${show(1, 1)} ${show(20, 30)}`);
click(20, 30);
expect("a paint click on the flat subject takes it too", purple(20, 30) && purple(14, 22), `${show(20, 30)} ${show(14, 22)}`);
const handPainted = stats.painted;
editor.autoDetect(0.3);
expect("a rerun of autoDetect keeps the hand marks", purple(20, 30) && stats.painted >= handPainted,
	`painted ${handPainted} -> ${stats.painted}`);

const picked = editor.options();
expect("options carry the full-resolution mask and nothing else",
	picked?.mask?.length === WIDTH * HEIGHT && picked.maskWidth === WIDTH && picked.maskHeight === HEIGHT
		&& sum(picked.mask) === stats.painted && !("tolerance" in picked),
	`length ${picked?.mask?.length}, ${picked?.maskWidth}x${picked?.maskHeight}, sum ${picked && sum(picked.mask)} painted ${stats.painted}`);
const kept = Uint8Array.from(picked?.mask ?? []);

box = { left: 12, top: 4, width: 200, height: 60 };
editor.clear();
editor.setBrush(4);
expect("a wide stage letterboxes the picture at scale 1", ground(74, 30) && plain(82, 30, 2, 30),
	`${show(74, 30)} ${show(82, 30)}`);
click(94, 6);
expect("a click in a letterboxed box marks the picture under it", purple(82, 2, 2, 2) && stats.painted > 0,
	`${show(82, 2)} painted ${stats.painted}`);
editor.clear();
click(22, 34);
expect("a click on the ground does nothing", stats.painted === 0, `painted ${stats.painted}`);

box = { left: 0, top: 0, width: 160, height: 240 };
editor.clear();
click(16, 16);
expect("a scaled display maps the pointer to the picture", purple(16, 16, 4, 4) && plain(80, 120, 20, 30),
	`${show(16, 16)} ${show(80, 120)}`);

box = { left: 0, top: 0, width: WIDTH, height: HEIGHT };
globalThis.devicePixelRatio = 2;
editor.clear();
editor.setBrush(4);
click(4, 4);
expect("the device pixel ratio sizes the stage and maps the pointer",
	purple(8, 8, 4, 4) && stats.painted > 0 && !ground(78, 118),
	`frame ${frame.width}x${frame.height}, ${show(8, 8)} ${show(78, 118)} painted ${stats.painted}`);
globalThis.devicePixelRatio = 1;
editor.clear();
editor.fit();

await editor.load(asset);
expect("a fresh load has no history", !editor.canUndo() && !editor.canRedo());
click(4, 4);
const wallCount = stats.painted;
expect("an edit can be undone", wallCount > 0 && editor.canUndo() && stats.canUndo, `painted ${wallCount}`);
expect("undo goes back to the empty picture", editor.undo() === true && stats.painted === 0 && plain(4, 4),
	`painted ${stats.painted}`);
expect("redo brings the wall back", editor.redo() === true && stats.painted === wallCount && purple(4, 4),
	`painted ${stats.painted}`);
expect("redo stops at the newest state", editor.redo() === false && stats.canRedo === false);
editor.undo();
editor.autoDetect(0.18);
expect("a new edit drops the undone future", !editor.canRedo() && stats.painted > 0, `painted ${stats.painted}`);

editor.clear();
for (let n = 0; n < MATTE_HISTORY + 3; n += 1) {
	if (n % 2 === 0) click(4, 4);
	else editor.clear();
}
let undos = 0;
while (editor.undo()) undos += 1;
expect("the history keeps exactly MATTE_HISTORY undo steps", undos === MATTE_HISTORY && !editor.canUndo() && stats.painted >= 0,
	`undos ${undos}`);

await editor.load(asset);
expect("a load starts at zoom 1", editor.zoom() === 1 && stats.zoom === 1, `zoom ${editor.zoom()}`);
editor.zoomBy(2);
expect("zoomBy doubles the zoom", editor.zoom() === 2 && stats.zoom === 2, `zoom ${editor.zoom()}`);
editor.setBrush(2);
click(4, 4);
expect("painting at zoom 2 marks the wall and spares the subject", purple(4, 4) && plain(20, 30),
	`${show(4, 4)} ${show(20, 30)}`);

editor.clear();
const beforePan = frameAt(2, 30);
handlers.get("keydown")?.({ key: " " });
send("pointerdown", 30, 30);
send("pointermove", 10, 30);
send("pointerup", 10, 30);
handlers.get("keyup")?.({ key: " " });
expect("a space drag pans and never paints",
	stats.painted === 0 && (!near(frameAt(2, 30), beforePan) || editor.zoom() === 1),
	`painted ${stats.painted}, ${beforePan.join(",")} -> ${frameAt(2, 30).join(",")}`);

editor.fit();
expect("fit goes back to the whole picture", editor.zoom() === 1 && plain(1, 1) && plain(20, 30), `zoom ${editor.zoom()}`);
for (let n = 0; n < 20; n += 1) editor.zoomBy(2);
const most = editor.zoom();
for (let n = 0; n < 40; n += 1) editor.zoomBy(0.5);
expect("zoom stays between 1 and MAX_ZOOM", most === MAX_ZOOM && editor.zoom() === 1, `max ${most}, min ${editor.zoom()}`);

editor.clear();
expect("clear empties the layer", stats.painted === 0 && plain(1, 1) && plain(20, 30) && editor.options() === null,
	`painted ${stats.painted}`);
expect("setMask restores a stored selection", editor.setMask(kept, WIDTH, HEIGHT) === true && purple(1, 1) && stats.painted === sum(kept),
	`painted ${stats.painted}, kept ${sum(kept)}`);
expect("setMask refuses a mask of another size", editor.setMask(new Uint8Array(9), 3, 3) === false);

editor.dispose();
expect("dispose removes every listener", handlers.size === 0, `left ${[...handlers.keys()].join(",")}`);

if (failures) {
	console.log(`${failures} matte editor check(s) FAIL`);
	process.exit(1);
}
console.log("all matte editor checks PASS");
