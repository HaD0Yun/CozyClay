#!/usr/bin/env node
// The background editor, driven without a browser. The canvas, the pointer and
// the decoder are faked, and every assertion is about pixels the fake canvas
// received: the editor opens on the untouched picture, the brush lays purple,
// the eraser takes it away again, and the mask handed over is what was on
// screen.
import { MATTE_HISTORY, MATTE_PURPLE, MAX_ZOOM, createMatteEditor } from '../src/matte-editor.js';

let failures = 0;

function expect(name, condition, detail = '') {
	console.log(`${condition ? "PASS" : "FAIL"} ${name}${condition ? "" : ` — ${detail}`}`);
	if (!condition) failures += 1;
}

if (!globalThis.ImageData) {
	globalThis.ImageData = class {
		constructor(data, width, height = data.length / 4 / width) {
			this.data = data;
			this.width = width;
			this.height = height;
		}
	};
}
if (!globalThis.Blob) {
	globalThis.Blob = class {
		constructor(parts = []) {
			this.parts = parts;
		}
	};
}

// The picture: a red block (the subject) on a grey wall.
const WIDTH = 40;
const HEIGHT = 60;
const source = new Uint8ClampedArray(WIDTH * HEIGHT * 4);
for (let y = 0; y < HEIGHT; y += 1) {
	for (let x = 0; x < WIDTH; x += 1) {
		const at = (y * WIDTH + x) * 4;
		const subject = x >= 12 && x < 28 && y >= 20 && y < 46;
		const colour = subject ? [205, 55, 45] : [188, 190, 186];
		source.set([...colour, 255], at);
	}
}

const handlers = new Map();
let box = { left: 0, top: 0, width: 40, height: 60 };
let frame = null;

const context = {
	imageSmoothingEnabled: true,
	fillStyle: '',
	fillRect(x, y, width, height) {
		const data = new Uint8ClampedArray(width * height * 4);
		for (let at = 0; at < data.length; at += 4) data.set([20, 24, 25, 255], at);
		frame = { data, width, height };
	},
	drawImage(image, sx, sy, sw, sh, dx, dy, dw, dh) {
		const picture = image?.__image;
		if (!picture || !frame) return;
		const x0 = Math.max(0, Math.floor(dx));
		const y0 = Math.max(0, Math.floor(dy));
		const x1 = Math.min(frame.width, Math.ceil(dx + dw));
		const y1 = Math.min(frame.height, Math.ceil(dy + dh));
		for (let y = y0; y < y1; y += 1) {
			if (y < dy || y >= dy + dh) continue;
			const vy = Math.min(picture.height - 1, Math.max(0, Math.floor(sy + ((y - dy) / dh) * sh)));
			for (let x = x0; x < x1; x += 1) {
				if (x < dx || x >= dx + dw) continue;
				const vx = Math.min(picture.width - 1, Math.max(0, Math.floor(sx + ((x - dx) / dw) * sw)));
				const from = (vy * picture.width + vx) * 4;
				const to = (y * frame.width + x) * 4;
				for (let channel = 0; channel < 4; channel += 1) frame.data[to + channel] = picture.data[from + channel];
			}
		}
	},
};

const canvas = {
	width: 0,
	height: 0,
	addEventListener(type, handler) {
		handlers.set(type, handler);
	},
	removeEventListener(type) {
		handlers.delete(type);
	},
	setPointerCapture() {},
	releasePointerCapture() {},
	hasPointerCapture: () => false,
	getBoundingClientRect: () => ({ ...box }),
	getContext: () => context,
};

function makeCanvas(width, height) {
	const surface = {
		width,
		height,
		__image: null,
		getContext: () => ({
			drawImage() {},
			getImageData: (x, y, w, h) => ({ data: source.slice(), width: w, height: h }),
			putImageData(image) {
				surface.__image = image;
			},
		}),
	};
	return surface;
}

const asset = { id: `img-${'c'.repeat(32)}`, type: 'image/png', width: 40, height: 60, bytes: new ArrayBuffer(4) };
let last = null;
const editor = createMatteEditor(canvas, {
	onChange: (stats) => {
		last = stats;
	},
	createBitmap: async () => ({ width: 40, height: 60, close() {} }),
	makeCanvas,
});
await editor.load(asset);

const rgbAt = (data, width, x, y) => {
	const at = (y * width + x) * 4;
	return [data[at], data[at + 1], data[at + 2]];
};
const pixelAt = (x, y) => rgbAt(frame.data, frame.width, x, y);
const sourceAt = (x, y) => rgbAt(source, WIDTH, x, y);
const near = (a, b, slack = 3) => a.every((value, channel) => Math.abs(value - b[channel]) <= slack);
const purpleOf = (x, y) => sourceAt(x, y).map((value, channel) => value * 0.38 + MATTE_PURPLE[channel] * 0.62);
const isPurple = (x, y) => near(pixelAt(x, y), purpleOf(x, y));
const isPlain = (x, y) => near(pixelAt(x, y), sourceAt(x, y));
const pointer = (type, x, y) => handlers.get(type)({ clientX: x, clientY: y, pointerId: 1, preventDefault() {} });
const click = (x, y) => {
	pointer('pointerdown', x, y);
	pointer('pointerup', x, y);
};
const stats = () => JSON.stringify(last);
const GROUND = [20, 24, 25];

expect('after load the frame is 40 x 60', frame?.width === 40 && frame?.height === 60, `${frame?.width} x ${frame?.height}`);
expect(
	'the editor opens on the untouched picture',
	isPlain(1, 1) && isPlain(20, 30) && isPlain(38, 58) && last.painted === 0,
	stats(),
);
expect('nothing marked: no options and no paint', editor.options() === null && editor.hasPaint() === false);

editor.setBrush(4);
pointer('pointerdown', 4, 4);
pointer('pointermove', 4, 8);
expect('the brush shows purple while the pointer is down', isPurple(4, 4) && isPlain(30, 30), `${pixelAt(4, 4)}`);
const duringStroke = last.painted;
pointer('pointerup', 4, 8);
expect(
	'on release the whole wall grows from the stroke',
	last.painted > duringStroke * 5 && isPurple(36, 2) && isPurple(2, 56),
	`${duringStroke} -> ${last.painted}`,
);
expect('growth stops at the subject', isPlain(20, 30) && isPlain(14, 22), `${pixelAt(20, 30)} ${pixelAt(14, 22)}`);
expect('coverage is the wall share', last.coverage > 0.5 && last.coverage < 0.95, stats());

editor.setMode('erase');
editor.setBrush(4);
click(4, 4);
expect(
	'the eraser takes the whole wrongly taken region back',
	last.painted === 0 && isPlain(4, 4) && isPlain(36, 2) && isPlain(2, 56),
	stats(),
);

editor.setMode('paint');
click(4, 4);
const wall = last.painted;
editor.setMode('erase');
click(20, 30);
expect('the eraser cannot reach outside the selection', last.painted === wall && isPlain(20, 30), `${wall} -> ${last.painted}`);
editor.setMode('paint');

editor.clear();
expect('clear removes every mark', last.painted === 0 && isPlain(1, 1) && isPlain(20, 30), stats());

const added = editor.autoDetect(0.18);
expect(
	'the automatic pass takes the wall and leaves the subject',
	added > 0 && isPurple(1, 1) && isPurple(38, 58) && isPlain(20, 30),
	`added ${added}`,
);

click(20, 30);
expect('a stroke on the flat subject cuts it too', isPurple(20, 30) && isPurple(14, 22), `${pixelAt(20, 30)}`);
const beforeRerun = last.painted;
editor.autoDetect(0.3);
expect(
	'a rerun of the automatic pass keeps hand marks',
	isPurple(20, 30) && last.painted >= beforeRerun,
	`${beforeRerun} -> ${last.painted}`,
);

const options = editor.options();
const sum = (mask) => mask.reduce((total, value) => total + value, 0);
expect(
	'the handed-over mask is the full picture and equals what is purple',
	options?.mask.length === 2400 && options.maskWidth === 40 && options.maskHeight === 60 && sum(options.mask) === last.painted,
	`${options?.mask.length} ${options?.maskWidth} x ${options?.maskHeight}, ${options && sum(options.mask)} vs ${last.painted}`,
);
expect('the options carry no tolerance', options?.tolerance === undefined, `${options?.tolerance}`);
const saved = options.mask.slice();

box = { left: 12, top: 4, width: 200, height: 60 };
editor.clear();
editor.setBrush(4);
expect(
	'a wide box letterboxes the picture on the ground',
	near(pixelAt(74, 30), GROUND) && near(pixelAt(82, 30), sourceAt(2, 30)),
	`${pixelAt(74, 30)} ${pixelAt(82, 30)}`,
);
click(12 + 82, 4 + 2);
expect(
	'a press in the letterboxed picture marks the pixel under it',
	near(pixelAt(82, 2), purpleOf(2, 2)) && last.painted > 0,
	`${pixelAt(82, 2)} ${stats()}`,
);
editor.clear();
click(22, 34);
expect('a press on the ground does nothing', last.painted === 0, stats());

box = { left: 0, top: 0, width: 160, height: 240 };
editor.clear();
click(16, 16);
expect(
	'a scaled display maps the pointer to the picture',
	near(pixelAt(16, 16), purpleOf(4, 4)) && near(pixelAt(80, 120), sourceAt(20, 30)),
	`${pixelAt(16, 16)} ${pixelAt(80, 120)}`,
);
box = { left: 0, top: 0, width: 40, height: 60 };
editor.clear();
editor.fit();

globalThis.devicePixelRatio = 2;
editor.clear();
editor.setBrush(4);
click(4, 4);
expect(
	'at device pixel ratio 2 the press lands under the pointer',
	near(pixelAt(8, 8), purpleOf(4, 4)) && last.painted > 0,
	`${pixelAt(8, 8)} ${stats()}`,
);
expect('at device pixel ratio 2 the picture fills the stage', !near(pixelAt(78, 118), GROUND), `${pixelAt(78, 118)}`);
globalThis.devicePixelRatio = 1;
editor.clear();
editor.fit();

await editor.load(asset);
expect('a fresh load has no history', editor.canUndo() === false && editor.canRedo() === false);
click(4, 4);
const cutWall = last.painted;
expect('a stroke makes an undo step', cutWall > 0 && editor.canUndo() === true && last.canUndo === true, stats());
expect('undo takes the stroke back', editor.undo() === true && last.painted === 0 && isPlain(4, 4), stats());
expect('redo puts it back', editor.redo() === true && last.painted === cutWall && isPurple(4, 4), stats());
expect('redo past the newest step does nothing', editor.redo() === false && last.canRedo === false, stats());

editor.undo();
editor.autoDetect(0.18);
expect('a new edit drops the undone future', editor.canRedo() === false && last.painted > 0, stats());

editor.clear();
for (let pass = 0; pass < MATTE_HISTORY + 3; pass += 1) {
	if (pass % 2 === 0) click(4, 4);
	else editor.clear();
}
let undone = 0;
while (editor.undo()) undone += 1;
expect(`the buffer keeps ${MATTE_HISTORY} steps and no more`, undone === MATTE_HISTORY, `${undone}`);
expect('at the oldest step undo is spent', last.painted >= 0 && editor.canUndo() === false, stats());

await editor.load(asset);
expect('a load opens at zoom 1', editor.zoom() === 1 && last.zoom === 1, stats());
editor.zoomBy(2);
expect('zoomBy(2) doubles the zoom', editor.zoom() === 2 && last.zoom === 2, stats());
editor.setBrush(2);
click(4, 4);
expect(
	'a press while zoomed marks the picture under the pointer',
	isPurple(4, 4) && isPlain(20, 30),
	`${pixelAt(4, 4)} ${pixelAt(20, 30)}`,
);

editor.clear();
const beforePan = pixelAt(2, 30);
handlers.get('keydown')({ key: ' ' });
pointer('pointerdown', 30, 30);
handlers.get('pointermove')({ clientX: 10, clientY: 30, pointerId: 1, preventDefault() {} });
pointer('pointerup', 10, 30);
handlers.get('keyup')({ key: ' ' });
expect(
	'space-drag pans without painting',
	last.painted === 0 && (!near(pixelAt(2, 30), beforePan, 0) || editor.zoom() === 1),
	`${stats()} ${beforePan} -> ${pixelAt(2, 30)}`,
);

editor.fit();
expect('fit returns to the whole picture', editor.zoom() === 1 && isPlain(1, 1) && isPlain(20, 30), stats());

for (let index = 0; index < 20; index += 1) editor.zoomBy(2);
expect('zoom stops at the maximum', editor.zoom() === MAX_ZOOM, `${editor.zoom()}`);
for (let index = 0; index < 40; index += 1) editor.zoomBy(0.5);
expect('zoom stops at the whole picture', editor.zoom() === 1, `${editor.zoom()}`);
editor.fit();

editor.clear();
expect(
	'clear empties the layer',
	last.painted === 0 && isPlain(1, 1) && isPlain(20, 30) && editor.options() === null,
	stats(),
);
expect(
	'a stored mask comes back as purple',
	editor.setMask(saved, 40, 60) === true && isPurple(1, 1) && last.painted === sum(saved),
	stats(),
);
expect('a mask of the wrong size is refused', editor.setMask(new Uint8Array(9), 3, 3) === false);

editor.dispose();
expect('dispose removes every listener', handlers.size === 0, `${[...handlers.keys()]}`);

if (failures) process.exit(1);
console.log('all matte editor checks PASS');
