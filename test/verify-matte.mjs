#!/usr/bin/env node
// Background removal, tested on pictures whose right answer is exactly known.
// Synthetic images are deliberate: a photo can only be judged by eye, but a
// red square on a grey wall has an exact mask, and a shaded wall has an exact
// failure mode for a global threshold.
import { webcrypto } from "node:crypto";
import {
	applyMask,
	backgroundMask,
	borderSeeds,
	combineMask,
	cropPixels,
	cutOutBackground,
	decodeMask,
	encodeMask,
	opaqueBounds,
	paintMask,
	removeBackground,
} from "../src/matte.js";

let failures = 0;
const expect = (name, condition, detail = "") => {
	console.log(`${condition ? "PASS" : "FAIL"} ${name}${condition ? "" : ` — ${detail}`}`);
	if (!condition) failures += 1;
};

function picture(width, height, fn) {
	const data = new Uint8ClampedArray(width * height * 4);
	for (let y = 0; y < height; y += 1) {
		for (let x = 0; x < width; x += 1) {
			const [r, g, b, a = 255] = fn(x, y);
			data.set([r, g, b, a], (y * width + x) * 4);
		}
	}
	return { data, width, height };
}

const alphaAt = (image, x, y) => image.data[(y * image.width + x) * 4 + 3];
const inside = (box, x, y) => x >= box.x0 && x < box.x1 && y >= box.y0 && y < box.y1;

async function rejects(name, promise, pattern) {
	try {
		await promise;
		expect(name, false, "resolved");
	} catch (error) {
		expect(name, pattern.test(error.message), error.message);
	}
}

// --- a subject on a wall ---------------------------------------------------
const BOX = { x0: 20, y0: 30, x1: 60, y1: 90 };
const flat = picture(80, 120, (x, y) => (inside(BOX, x, y) ? [200, 60, 50] : [190, 192, 188]));
const cut = removeBackground(flat, { shrink: 0, feather: 0 });
expect("the wall is gone", alphaAt(cut, 2, 2) === 0 && alphaAt(cut, 78, 118) === 0 && alphaAt(cut, 40, 10) === 0);
expect("the subject is untouched", alphaAt(cut, 40, 60) === 255 && alphaAt(cut, 21, 31) === 255 && alphaAt(cut, 59, 89) === 255);
let exact = true;
for (let y = 0; y < 120 && exact; y += 1) {
	for (let x = 0; x < 80; x += 1) {
		if ((alphaAt(cut, x, y) > 0) !== inside(BOX, x, y)) {
			exact = false;
			break;
		}
	}
}
expect("the mask is exact on a flat wall", exact);
expect("removed counts the wall", cut.removed === 80 * 120 - 40 * 60, String(cut.removed));
expect("the source is not mutated", flat.data[3] === 255 && flat.data[flat.data.length - 1] === 255);

// --- a shaded wall -----------------------------------------------------------
const graded = picture(80, 120, (x, y) => {
	if (inside(BOX, x, y)) return [40, 90, 190];
	const shade = Math.round((y / 119) * 80);
	return [150 + shade, 150 + shade, 148 + shade];
});
const gradedCut = removeBackground(graded, { tolerance: 0.1, shrink: 0, feather: 0 });
expect("a shaded wall goes in one piece", alphaAt(gradedCut, 5, 5) === 0 && alphaAt(gradedCut, 5, 60) === 0 && alphaAt(gradedCut, 5, 118) === 0);
expect("the subject survives a shaded wall", alphaAt(gradedCut, 40, 60) === 255);

// --- a subject touching the edge ---------------------------------------------
const ROOTED = { x0: 30, y0: 60, x1: 50, y1: 120 };
const rooted = picture(80, 120, (x, y) => (inside(ROOTED, x, y) ? [30, 140, 60] : [205, 203, 200]));
const rootedCut = removeBackground(rooted, { shrink: 0, feather: 0 });
expect("a subject on the bottom edge keeps its feet", alphaAt(rootedCut, 40, 119) === 255 && alphaAt(rootedCut, 40, 80) === 255);
expect("the wall around a rooted subject goes", alphaAt(rootedCut, 5, 119) === 0 && alphaAt(rootedCut, 70, 60) === 0);

// --- pointed at a colour -----------------------------------------------------
const twoWalls = picture(60, 60, (x, y) => (y < 30 ? [40, 40, 44] : [220, 220, 216]));
const pointed = removeBackground(twoWalls, { points: [{ x: 5, y: 50 }], tolerance: 0.12, shrink: 0, feather: 0 });
expect("a clicked colour is removed", alphaAt(pointed, 30, 50) === 0);
expect("an unclicked colour stays", alphaAt(pointed, 30, 5) === 255);
expect("one point gives one seed", borderSeeds(twoWalls, [{ x: 5, y: 50 }]).seeds.length === 3);

// --- shrink and feather ------------------------------------------------------
const shrunk = removeBackground(flat, { shrink: 1, feather: 0 });
expect("shrink eats the corner", alphaAt(shrunk, 20, 30) === 0);
expect("shrink keeps the inside", alphaAt(shrunk, 22, 32) === 255);
const feathered = removeBackground(flat, { shrink: 0, feather: 1 });
const edge = alphaAt(feathered, 20, 60);
expect("feather softens the edge", edge > 0 && edge < 255, String(edge));
expect("feather keeps the interior solid", alphaAt(feathered, 40, 60) === 255, String(edge));

// --- trim --------------------------------------------------------------------
const bounds = opaqueBounds(cut);
expect("opaque bounds fit the subject", bounds && bounds.x === 20 && bounds.y === 30 && bounds.width === 40 && bounds.height === 60, JSON.stringify(bounds));
const cropped = cropPixels(cut, bounds);
expect("crop keeps the subject", cropped.width === 40 && cropped.height === 60 && alphaAt(cropped, 0, 0) === 255);
expect("an empty picture has no bounds", opaqueBounds(picture(4, 4, () => [0, 0, 0, 0])) === null);

// --- the browser glue --------------------------------------------------------
if (!globalThis.ImageData) {
	globalThis.ImageData = class ImageData {
		constructor(data, width, height) {
			this.data = data;
			this.width = width;
			this.height = height ?? data.length / 4 / width;
		}
	};
}

function stubs(source) {
	return {
		subtle: webcrypto.subtle,
		createBitmap: async () => ({ width: source.width, height: source.height, close() {} }),
		makeCanvas(width, height) {
			const store = new Uint8ClampedArray(width * height * 4);
			return {
				getContext: () => ({
					drawImage: () => store.set(source.data.subarray(0, store.length)),
					getImageData: () => ({ data: new Uint8ClampedArray(source.data), width: source.width, height: source.height }),
					putImageData: (image) => store.set(image.data),
				}),
				convertToBlob: async ({ type }) => ({ type, arrayBuffer: async () => store.slice().buffer }),
			};
		},
	};
}

const asset = { id: `img-${"a".repeat(32)}`, type: "image/png", width: 80, height: 120, bytes: new ArrayBuffer(8), name: "sofa.png" };
const result = await cutOutBackground(asset, { shrink: 0, feather: 0 }, stubs(flat));
expect("the cut is a new png asset", result.asset.id !== asset.id && result.asset.type === "image/png");
expect("the cut is trimmed to the subject", result.asset.width === 40 && result.asset.height === 60);
expect("the cut keeps the name", result.asset.name === "sofa.png");
expect("heightScale follows the trim", Math.abs(result.heightScale - 60 / 120) < 1e-9, String(result.heightScale));
expect("removed is a share of the frame", Math.abs(result.removed - (9600 - 2400) / 9600) < 1e-9, String(result.removed));
const untrimmed = await cutOutBackground(asset, { shrink: 0, feather: 0, trim: false }, stubs(flat));
expect("trim false keeps the frame", untrimmed.asset.width === 80 && untrimmed.heightScale === 1);
await rejects("removing everything is refused", cutOutBackground(asset, { tolerance: 1.5 }, stubs(flat)), /lower tolerance/);
await rejects("a missing asset is refused", cutOutBackground(null, {}, stubs(flat)), /asset record/);

// --- mask, brush, combine ----------------------------------------------------
const size = { width: 80, height: 120 };
const mask = backgroundMask(flat, {});
expect("backgroundMask marks the wall", mask[0] === 1 && mask[60 * 80 + 40] === 0 && mask.length === 9600);
const paint = new Int8Array(9600);
const painted = paintMask(paint, size, { x: 40, y: 60, radius: 4, value: 1 });
expect("a brush stroke paints a disc", painted > 40 && painted < 60 && paint[60 * 80 + 40] === 1 && paint[60 * 80 + 50] === 0, String(painted));
expect("painting the same disc again changes nothing", paintMask(paint, size, { x: 40, y: 60, radius: 4, value: 1 }) === 0);
const cornerPainted = paintMask(paint, size, { x: 0, y: 0, radius: 3, value: 1 });
expect("a stroke at the edge does not wrap", cornerPainted > 0 && paint[79] === 0, String(cornerPainted));
const combined = combineMask(mask, paint, size);
expect("paint marks background over the mask", combined[60 * 80 + 40] === 1 && mask[60 * 80 + 40] === 0);
const restore = new Int8Array(9600);
paintMask(restore, size, { x: 5, y: 5, radius: 3, value: -1 });
expect("a negative stroke puts pixels back", combineMask(mask, restore, size)[5 * 80 + 5] === 0);
expect("no paint leaves the mask", combineMask(mask, null, size)[0] === 1);
const halfPaint = new Int8Array(40 * 60);
paintMask(halfPaint, { width: 40, height: 60 }, { x: 20, y: 30, radius: 3, value: 1 });
const scaled = combineMask(mask, halfPaint, { width: 80, height: 120, paintWidth: 40, paintHeight: 60 });
expect("a smaller paint layer scales up", scaled[60 * 80 + 40] === 1 && scaled[35 * 80 + 25] === 0);
const applied = applyMask(flat, mask, { shrink: 0, feather: 0 });
expect("applyMask cuts the mask", applied.removed === 9600 - 2400 && alphaAt(applied, 2, 2) === 0, String(applied.removed));
const painterly = removeBackground(flat, { mask: combined, shrink: 0, feather: 0 });
const combinedSum = combined.reduce((sum, value) => sum + value, 0);
expect("a given mask is used as is", painterly.removed === combinedSum && painterly.removed > applied.removed, `${painterly.removed} vs ${applied.removed}`);
const paintedCut = await cutOutBackground(asset, { shrink: 0, feather: 0, paint, paintWidth: 80, paintHeight: 120 }, stubs(flat));
expect("paint changes the stored cut", paintedCut.asset.id !== result.asset.id);
const handCut = await cutOutBackground(asset, { shrink: 0, feather: 0, mask: combined }, stubs(flat));
expect("a hand mask cuts the picture", handCut.asset.width === 40 && handCut.asset.height === 60 && handCut.removed > result.removed,
	JSON.stringify({ width: handCut.asset.width, height: handCut.asset.height, removed: handCut.removed }));
await rejects("a mask of another size is refused", cutOutBackground(asset, { mask: new Uint8Array(4) }, stubs(flat)), /different picture/);

// --- the mask as a file ------------------------------------------------------
function maskCanvas(width, height) {
	const store = new Uint8ClampedArray(width * height * 4);
	return {
		getContext: () => ({
			drawImage: () => {},
			putImageData: (image) => store.set(image.data),
			getImageData: () => ({ data: new Uint8ClampedArray(store), width, height }),
		}),
		convertToBlob: async ({ type }) => ({ type, arrayBuffer: async () => store.slice().buffer }),
	};
}
const encoded = await encodeMask(mask, size, { makeCanvas: maskCanvas });
expect("a mask encodes to a picture", encoded.byteLength === 80 * 120 * 4, String(encoded.byteLength));
const decoded = await decodeMask({ bytes: encoded, type: "image/png" }, {
	createBitmap: async () => ({ width: 80, height: 120, close() {} }),
	makeCanvas: () => ({
		getContext: () => ({
			drawImage: () => {},
			getImageData: () => ({ data: new Uint8ClampedArray(encoded), width: 80, height: 120 }),
		}),
	}),
});
let roundTrip = decoded.width === 80 && decoded.height === 120;
for (let i = 0; i < 9600 && roundTrip; i += 1) if (decoded.mask[i] !== mask[i]) roundTrip = false;
expect("a mask survives the round trip", roundTrip);

// --- fenced growth -----------------------------------------------------------
const fence = new Uint8Array(9600);
fence.fill(1, 0, 60 * 80);
const fenced = backgroundMask(flat, { points: [{ x: 2, y: 2 }], tolerance: 0.18, within: fence });
expect("growth stays inside the fence", fenced[2 * 80 + 2] === 1 && fenced[30 * 80 + 2] === 1 && fenced[80 * 80 + 2] === 0);
const outside = backgroundMask(flat, { points: [{ x: 2, y: 100 }], tolerance: 0.18, within: fence });
expect("a seed outside the fence grows nothing", outside.every((value) => value === 0));

// --- thin things survive -----------------------------------------------------
const COMB_TEETH = [[20, 1], [30, 2], [45, 3], [60, 4], [75, 6], [95, 10]];
const onComb = (x, y) => (y >= 60 && y <= 69 && x >= 10 && x <= 129)
	|| (y >= 20 && y <= 59 && COMB_TEETH.some(([start, width]) => x >= start && x < start + width));
const comb = picture(140, 80, (x, y) => (onComb(x, y) ? [60, 70, 120] : [200, 202, 198]));
const combed = removeBackground(comb, { tolerance: 0.18, shrink: 1, feather: 0 });
const solid = COMB_TEETH.map(([start, width]) => {
	let count = 0;
	for (let x = start; x < start + width; x += 1) if (alphaAt(combed, x, 40) >= 128) count += 1;
	return count;
});
const teethDetail = JSON.stringify(COMB_TEETH.map(([, width], n) => `${width}px→${solid[n]}`));
expect("teeth up to three pixels are not trimmed", solid[0] === 1 && solid[1] === 2 && solid[2] === 3, teethDetail);
expect("wider teeth lose one pixel per side", solid[3] === 2 && solid[4] === 4 && solid[5] === 8, teethDetail);

// --- the rim -----------------------------------------------------------------
const WALL = [200, 202, 198];
const SUBJECT = [60, 70, 120];
const blend = (t) => WALL.map((wall, c) => Math.round(wall * (1 - t) + SUBJECT[c] * t));
const rimmed = picture(60, 40, (x, y) => {
	if (x >= 20 && x <= 39 && y >= 12 && y <= 27) return SUBJECT;
	if (x >= 19 && x <= 40 && y >= 11 && y <= 28) return blend(0.5);
	if (x >= 18 && x <= 41 && y >= 10 && y <= 29) return blend(0.15);
	return WALL;
});
const rimMask = backgroundMask(rimmed, { tolerance: 0.18 });
expect("the half-wall rim survives without trim", alphaAt(applyMask(rimmed, rimMask, { shrink: 0, feather: 0 }), 19, 20) > 0);
const rimTrimmed = applyMask(rimmed, rimMask, { shrink: 1, feather: 0 });
expect("shrink takes the rim and keeps the subject", alphaAt(rimTrimmed, 19, 20) === 0 && alphaAt(rimTrimmed, 20, 20) === 255);

if (failures) process.exit(1);
console.log("all matte checks PASS");
