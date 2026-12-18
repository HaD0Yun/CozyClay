#!/usr/bin/env node
// Picture cutouts: synthetic pictures whose correct mask is known exactly. The pixel work (grown mask, paint, rim
// trim, feather, bounds) is the kernel's and is tested beside its Rust (cc-viewport matte.rs); this checks the
// browser glue of src/matte.js through the kernel: the cut asset, the mask file and its refusals.
import { webcrypto } from "node:crypto";
import { cutOutBackground, decodeMask, encodeMask } from "../src/matte.js";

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

const WALL = [190, 192, 188];
const flat = picture(80, 120, (x, y) => (inBox(x, y, 20, 30, 59, 89) ? [200, 60, 50] : WALL));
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
// the flat picture's background: everything outside the box
const mask = new Uint8Array(9600).map((_cell, index) => (inBox(index % 80, Math.floor(index / 80), 20, 30, 59, 89) ? 0 : 1));
// a painted block inside the subject forces it to background too
const paint = new Int8Array(9600);
for (let y = 56; y <= 64; y += 1) for (let x = 36; x <= 44; x += 1) paint[at(x, y)] = 1;
const combined = mask.map((cell, index) => (paint[index] > 0 ? 1 : cell));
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

if (failures) process.exit(1);
console.log("all matte checks PASS");
