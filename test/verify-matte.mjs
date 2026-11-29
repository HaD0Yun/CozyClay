#!/usr/bin/env node
// Picture cutouts: synthetic pictures whose correct mask is known exactly.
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
function expect(name, condition, detail = "") {
	console.log(`${condition ? "PASS" : "FAIL"} ${name}${condition ? "" : ` — ${detail}`}`);
	if (!condition) failures += 1;
}
async function expectReject(name, promise, pattern) {
	try {
		await promise;
		expect(name, false, "resolved instead of rejecting");
	} catch (error) {
		expect(name, pattern.test(error?.message ?? ""), `message: ${error?.message}`);
	}
}

function picture(width, height, colourAt) {
	const data = new Uint8ClampedArray(width * height * 4);
	for (let y = 0; y < height; y += 1) {
		for (let x = 0; x < width; x += 1) {
			const [r, g, b, a = 255] = colourAt(x, y);
			data.set([r, g, b, a], (y * width + x) * 4);
		}
	}
	return { data, width, height };
}
const inBox = (x, y, x0, y0, x1, y1) => x >= x0 && x <= x1 && y >= y0 && y <= y1;
const alphaAt = (pixels, x, y) => pixels.data[(y * pixels.width + x) * 4 + 3];
const blend = (from, to, share) => from.map((value, index) => Math.round(value + (to[index] - value) * share));
const cut = (pixels, options = {}) => removeBackground(pixels, { shrink: 0, feather: 0, ...options });

const WALL = [190, 192, 188];
const flat = picture(80, 120, (x, y) => (inBox(x, y, 20, 30, 59, 89) ? [200, 60, 50] : WALL));
const graded = picture(80, 120, (x, y) => {
	if (inBox(x, y, 20, 30, 59, 89)) return [40, 90, 190];
	const shade = Math.round((y / 119) * 80);
	return [150 + shade, 150 + shade, 148 + shade];
});
const rooted = picture(80, 120, (x, y) => (inBox(x, y, 30, 60, 49, 119) ? [30, 140, 60] : [205, 203, 200]));
const twoWalls = picture(60, 60, (_x, y) => (y < 30 ? [40, 40, 44] : [220, 220, 216]));
const COMB = [60, 70, 120];
const COMB_WALL = [200, 202, 198];
const TEETH = [[20, 1], [30, 2], [45, 3], [60, 4], [75, 6], [95, 10]];
const comb = picture(140, 80, (x, y) => {
	if (inBox(x, y, 10, 60, 129, 69)) return COMB;
	if (y >= 20 && y <= 59 && TEETH.some(([start, width]) => x >= start && x < start + width)) return COMB;
	return COMB_WALL;
});
const rimmed = picture(60, 40, (x, y) => {
	if (inBox(x, y, 20, 12, 39, 27)) return COMB;
	if (inBox(x, y, 19, 11, 40, 28)) return blend(COMB_WALL, COMB, 0.5);
	if (inBox(x, y, 18, 10, 41, 29)) return blend(COMB_WALL, COMB, 0.15);
	return COMB_WALL;
});

/* ------------------------------ pure cuts ------------------------------ */

const flatCut = cut(flat);
expect("flat: wall corners and top are cleared", [[2, 2], [78, 118], [40, 10]].every(([x, y]) => alphaAt(flatCut, x, y) === 0));
expect("flat: subject centre and corners stay", [[40, 60], [21, 31], [59, 89]].every(([x, y]) => alphaAt(flatCut, x, y) === 255));
let exact = true;
for (let y = 0; y < 120 && exact; y += 1) {
	for (let x = 0; x < 80; x += 1) {
		if ((alphaAt(flatCut, x, y) > 0) !== inBox(x, y, 20, 30, 59, 89)) { exact = false; break; }
	}
}
expect("flat: alpha > 0 exactly inside the box", exact);
expect("flat: removed counts the wall", flatCut.removed === 7200, `removed ${flatCut.removed}`);
expect("flat: the source is untouched", flat.data[3] === 255 && flat.data[flat.data.length - 1] === 255);

const gradedCut = cut(graded, { tolerance: 0.1 });
expect("graded: the shaded wall goes at every height", [[5, 5], [5, 60], [5, 118]].every(([x, y]) => alphaAt(gradedCut, x, y) === 0));
expect("graded: the subject stays", alphaAt(gradedCut, 40, 60) === 255);

const rootedCut = cut(rooted);
expect("rooted: a subject on the bottom edge stays", alphaAt(rootedCut, 40, 119) === 255 && alphaAt(rootedCut, 40, 80) === 255);
expect("rooted: the wall beside it goes", alphaAt(rootedCut, 5, 119) === 0 && alphaAt(rootedCut, 70, 60) === 0);

const clicked = cut(twoWalls, { points: [{ x: 5, y: 50 }], tolerance: 0.12 });
expect("point: the clicked wall goes, the other stays", alphaAt(clicked, 30, 50) === 0 && alphaAt(clicked, 30, 5) === 255);
expect("point: one point gives one seed", borderSeeds(twoWalls, [{ x: 5, y: 50 }]).seeds.length === 3);

const shrunk = cut(flat, { shrink: 1 });
expect("shrink 1 trims the subject corner", alphaAt(shrunk, 20, 30) === 0 && alphaAt(shrunk, 22, 32) === 255);
const feathered = cut(flat, { feather: 1 });
const edgeAlpha = alphaAt(feathered, 20, 60);
expect("feather 1 softens the edge only", edgeAlpha > 0 && edgeAlpha < 255 && alphaAt(feathered, 40, 60) === 255, `edge ${edgeAlpha}`);

/* --------------------------------- trim --------------------------------- */

const bounds = opaqueBounds(flatCut);
expect("opaqueBounds hugs the subject", JSON.stringify(bounds) === JSON.stringify({ x: 20, y: 30, width: 40, height: 60 }), JSON.stringify(bounds));
const cropped = cropPixels(flatCut, bounds);
expect("cropPixels gives the box", cropped.width === 40 && cropped.height === 60 && alphaAt(cropped, 0, 0) === 255);
expect("opaqueBounds of nothing is null", opaqueBounds(picture(4, 4, () => [0, 0, 0, 0])) === null);

/* ----------------------------- browser glue ----------------------------- */

if (typeof globalThis.ImageData === "undefined") {
	globalThis.ImageData = class {
		constructor(data, width, height) {
			this.data = data;
			this.width = width;
			this.height = height ?? data.length / 4 / width;
		}
	};
}

function stubsFor(source) {
	return {
		subtle: webcrypto.subtle,
		createBitmap: async () => ({ width: source.width, height: source.height, close() {} }),
		makeCanvas: (width, height) => {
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
const deps = stubsFor(flat);

const plain = await cutOutBackground(asset, { shrink: 0, feather: 0 }, deps);
expect("cut: a new picture asset", plain.asset.id !== asset.id && plain.asset.type === "image/png" && plain.asset.name === "sofa.png");
expect("cut: trimmed to the subject", plain.asset.width === 40 && plain.asset.height === 60, `${plain.asset.width}x${plain.asset.height}`);
expect("cut: heightScale", Math.abs(plain.heightScale - 0.5) < 1e-9, String(plain.heightScale));
expect("cut: removed share", Math.abs(plain.removed - 0.75) < 1e-9, String(plain.removed));
const untrimmed = await cutOutBackground(asset, { shrink: 0, feather: 0, trim: false }, deps);
expect("cut: trim false keeps the frame", untrimmed.asset.width === 80 && untrimmed.heightScale === 1);
await expectReject("cut: too high a tolerance is refused", cutOutBackground(asset, { tolerance: 1.5 }, deps), /lower tolerance/);
await expectReject("cut: no asset is refused", cutOutBackground(null, {}, deps), /asset record/);

/* ------------------------ mask, brush and combine ------------------------ */

const size = { width: 80, height: 120 };
const at = (x, y) => y * 80 + x;
const mask = backgroundMask(flat);
expect("mask: one cell per pixel", mask.length === 9600 && mask[0] === 1 && mask[at(40, 60)] === 0);
const paint = new Int8Array(9600);
const painted = paintMask(paint, size, { x: 40, y: 60, radius: 4, value: 1 });
expect("brush: a disc of cells", painted > 40 && painted < 60 && paint[at(40, 60)] === 1 && paint[at(50, 60)] === 0, `changed ${painted}`);
expect("brush: the same stroke changes nothing", paintMask(paint, size, { x: 40, y: 60, radius: 4, value: 1 }) === 0);
expect("brush: no wrap at the left edge", paintMask(paint, size, { x: 0, y: 0, radius: 3 }) > 0 && paint[79] === 0);
const combined = combineMask(mask, paint, size);
expect("combine: paint wins, the auto mask is kept", combined[at(40, 60)] === 1 && mask[at(40, 60)] === 0);
const keep = new Int8Array(9600);
paintMask(keep, size, { x: 5, y: 5, radius: 3, value: -1 });
expect("combine: negative paint keeps", combineMask(mask, keep, size)[at(5, 5)] === 0);
expect("combine: no paint is a copy", combineMask(mask, null, size)[0] === 1);
const coarse = new Int8Array(40 * 60);
paintMask(coarse, { width: 40, height: 60 }, { x: 20, y: 30, radius: 3 });
const scaled = combineMask(mask, coarse, { ...size, paintWidth: 40, paintHeight: 60 });
expect("combine: a coarse layer scales up", scaled[at(40, 60)] === 1 && scaled[at(25, 35)] === 0);
const applied = applyMask(flat, mask, { shrink: 0, feather: 0 });
expect("applyMask: the grown mask", applied.removed === 7200 && alphaAt(applied, 2, 2) === 0);
const setCells = combined.reduce((sum, cell) => sum + cell, 0);
const given = removeBackground(flat, { mask: combined, shrink: 0, feather: 0 });
expect("removeBackground: a given mask is used as is", given.removed === setCells && setCells > 7200, `${given.removed} vs ${setCells}`);
const brushed = await cutOutBackground(asset, { shrink: 0, feather: 0, paint, paintWidth: 80, paintHeight: 120 }, deps);
expect("cut: paint changes the picture", brushed.asset.id !== plain.asset.id);
const masked = await cutOutBackground(asset, { shrink: 0, feather: 0, mask: combined }, deps);
expect("cut: a given mask", masked.asset.width === 40 && masked.asset.height === 60 && masked.removed > plain.removed);
await expectReject("cut: a mask of another size is refused", cutOutBackground(asset, { mask: new Uint8Array(4) }, deps), /different picture/);

/* --------------------------- the mask as a file --------------------------- */

function fileCanvas(readBack) {
	return (width, height) => {
		const store = new Uint8ClampedArray(width * height * 4);
		return {
			getContext: () => ({
				drawImage: () => {},
				getImageData: (_x, _y, w, h) => ({ data: readBack ? new Uint8ClampedArray(readBack) : store.slice(), width: w, height: h }),
				putImageData: (image) => store.set(image.data),
			}),
			convertToBlob: async () => ({ arrayBuffer: async () => store.slice().buffer }),
		};
	};
}
const encoded = await encodeMask(mask, size, { makeCanvas: fileCanvas(null) });
expect("encodeMask: one RGBA pixel per cell", encoded.byteLength === 38400, String(encoded.byteLength));
const decoded = await decodeMask({ bytes: encoded, type: "image/png" }, {
	createBitmap: async () => ({ width: 80, height: 120, close() {} }),
	makeCanvas: fileCanvas(encoded),
});
expect("decodeMask: size", decoded.width === 80 && decoded.height === 120);
expect("decodeMask: the same mask back", decoded.mask.length === mask.length && decoded.mask.every((cell, index) => cell === mask[index]));

/* ----------------------------- fenced growth ----------------------------- */

const fence = new Uint8Array(9600).map((_cell, index) => (index < 60 * 80 ? 1 : 0));
const fenced = backgroundMask(flat, { points: [{ x: 2, y: 2 }], tolerance: 0.18, within: fence });
expect("fence: growth stops at the fence", fenced[at(2, 2)] === 1 && fenced[at(2, 30)] === 1 && fenced[at(2, 80)] === 0);
const outside = backgroundMask(flat, { points: [{ x: 2, y: 100 }], tolerance: 0.18, within: fence });
expect("fence: a start outside grows nothing", outside.every((cell) => cell === 0));

/* ------------------------------ thin things ------------------------------ */

const combCut = removeBackground(comb, { tolerance: 0.18, shrink: 1, feather: 0 });
const survived = TEETH.map(([start, width]) => {
	let kept = 0;
	for (let x = start; x < start + width; x += 1) if (alphaAt(combCut, x, 40) >= 128) kept += 1;
	return kept;
});
expect("thin teeth survive the rim trim", survived.join(",") === "1,2,3,2,4,8",
	TEETH.map(([, width], index) => `${width}px→${survived[index]}`).join(" "));

/* ---------------------------------- rim ---------------------------------- */

const rimMask = backgroundMask(rimmed, { tolerance: 0.18 });
expect("rim: the inner ring is kept by the grown mask", alphaAt(applyMask(rimmed, rimMask, { shrink: 0, feather: 0 }), 19, 20) > 0);
const rimTrimmed = applyMask(rimmed, rimMask, { shrink: 1, feather: 0 });
expect("rim: shrink 1 trims the ring, not the subject", alphaAt(rimTrimmed, 19, 20) === 0 && alphaAt(rimTrimmed, 20, 20) === 255);

if (failures) process.exit(1);
console.log("all matte checks PASS");
