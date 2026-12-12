/**
 * Picture cutouts without a model: the background is the region that grows
 * inward from the frame edges (or from clicked points) through colours close
 * to the background. Good for product shots and subjects against a wall, not
 * for busy scenes.
 *
 * The pixel work is the kernel's (viewport module, crate cc-viewport
 * matte.rs: the grown mask, the paint layer, rim trim, feather, edge
 * clean-up, the box and the crop, a mask to and from its picture). What stays
 * here is the browser's: decoding a picture, PNG encoding, the asset record.
 * Every browser API is an injectable dependency so node can test them.
 *
 * A mask holds 1 for background and 0 for keep, one cell per pixel. A paint
 * layer is signed: positive forces background, negative forces keep, zero
 * leaves the grown mask alone.
 */
import { assetIdForBytes, normalizeAsset } from "./scene-assets.js";
import { loadViewWasm } from "./kernel/view-wasm.js";
import { matte_cut as matteCut, matte_mask_rgba as maskRgba, matte_mask_of as maskOf } from "./kernel/viewport/cc_viewport.js";

const PNG = "image/png";

/* ----------------------------- browser glue ----------------------------- */

function defaultCanvas(width, height) {
	if (typeof OffscreenCanvas === "undefined") throw new Error("OffscreenCanvas is unavailable in this browser.");
	return new OffscreenCanvas(width, height);
}

function context2d(canvas, options) {
	const context = options ? canvas.getContext("2d", options) : canvas.getContext("2d");
	if (!context) throw new Error("Could not get a 2D canvas context.");
	return context;
}

async function encodePng(data, width, height, makeCanvas) {
	const canvas = makeCanvas(width, height);
	context2d(canvas).putImageData(new ImageData(data, width, height), 0, 0);
	const blob = await canvas.convertToBlob({ type: PNG });
	return blob.arrayBuffer();
}

// Decodes the asset's bytes into full image data; the bitmap is always
// released, whether reading worked or not.
async function decodePixels(asset, { createBitmap = globalThis.createImageBitmap, makeCanvas = defaultCanvas } = {}) {
	if (typeof createBitmap !== "function") throw new Error("createImageBitmap is unavailable in this browser.");
	const bitmap = await createBitmap(new Blob([asset.bytes], { type: asset.type }));
	try {
		const { width, height } = bitmap;
		const context = context2d(makeCanvas(width, height), { willReadFrequently: true });
		context.drawImage(bitmap, 0, 0);
		const image = context.getImageData(0, 0, width, height);
		return { data: image.data, width, height };
	} finally {
		if (typeof bitmap.close === "function") bitmap.close();
	}
}

/** The mask as PNG bytes: white for background, black for keep. */
export async function encodeMask(mask, size, { makeCanvas = defaultCanvas } = {}) {
	await loadViewWasm();
	const { width, height } = size;
	return encodePng(new Uint8ClampedArray(maskRgba(Uint8Array.from(mask), width, height).buffer), width, height, makeCanvas);
}

/** The mask stored as its own PNG asset record. */
export async function maskAsset(mask, { width, height, name = "matte" }, deps = {}) {
	const bytes = await encodeMask(mask, { width, height }, deps);
	const id = await assetIdForBytes(bytes, deps.subtle ?? globalThis.crypto?.subtle);
	const record = normalizeAsset({ id, type: PNG, width, height, bytes, name });
	if (!record) throw new Error("The matte could not be stored as a picture.");
	return record;
}

/** A stored mask PNG read back into a mask. */
export async function decodeMask(asset, deps = {}) {
	const [{ data, width, height }] = await Promise.all([decodePixels(asset, deps), loadViewWasm()]);
	return { mask: maskOf(data.subarray(0, width * height * 4)), width, height };
}

/** Cuts the background out of an image asset into a new PNG asset. */
export async function cutOutBackground(asset, options = {}, deps = {}) {
	if (!asset || !asset.bytes) throw new TypeError("cutOutBackground needs an asset record with bytes.");
	const { subtle = globalThis.crypto?.subtle, makeCanvas = defaultCanvas } = deps;
	const [source] = await Promise.all([decodePixels(asset, deps), loadViewWasm()]);
	const { width, height } = source;
	const { mask, paint, shrink = 1, feather = 1, trim, points = null, tolerance = 0.18 } = options;
	let out;
	try {
		out = matteCut(source.data, width, height, mask ? Uint8Array.from(mask) : undefined, paint ? Int8Array.from(paint) : undefined,
			JSON.stringify({ points: Array.isArray(points) ? points.map(({ x, y }) => ({ x, y })) : null, tolerance, shrink, feather, trim: trim !== false, paintWidth: options.paintWidth ?? width, paintHeight: options.paintHeight ?? height }));
	} catch (error) {
		throw error instanceof Error ? error : new Error(String(error));
	}
	const head = new DataView(out.buffer, out.byteOffset, 24);
	const result = { data: new Uint8ClampedArray(out.buffer, out.byteOffset + 24, out.length - 24), width: head.getUint32(0, true), height: head.getUint32(4, true) };
	const bytes = await encodePng(result.data, result.width, result.height, makeCanvas);
	const id = await assetIdForBytes(bytes, subtle);
	const record = normalizeAsset({ id, type: PNG, width: result.width, height: result.height, bytes, name: asset.name });
	if (!record) throw new Error("The cutout could not be stored as a picture.");
	return {
		asset: record,
		heightScale: head.getFloat64(8, true),
		removed: head.getFloat64(16, true),
	};
}
