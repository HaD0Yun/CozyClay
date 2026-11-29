/**
 * Picture cutouts without a model: the background is the region that grows
 * inward from the frame edges (or from clicked points) through colours close
 * to the background. Good for product shots and subjects against a wall, not
 * for busy scenes.
 *
 * Everything here works on plain pixel objects `{ data, width, height }`
 * (RGBA bytes, row-major) except the four async browser functions at the end,
 * which take every browser API as an injectable dependency so node can test
 * them.
 *
 * A mask holds 1 for background and 0 for keep, one cell per pixel. A paint
 * layer is signed: positive forces background, negative forces keep, zero
 * leaves the grown mask alone.
 */
import { assetIdForBytes, normalizeAsset } from "./scene-assets.js";

// The RGB distance between black and white: tolerances are fractions of it.
const MAX_COLOUR_DISTANCE = 441.67;
// A step between neighbours may only be this share of the global radius, so
// a soft shadow is followed while a subject's anti-aliased rim stops growth.
const LOCAL_SHARE = 0.42;
// A border colour group counts as background only when it is this common
// relative to the most common one; a subject touching an edge stays out.
const SEED_SHARE = 0.2;
// Border-touching opaque bits smaller than this share of the frame are
// frame lines baked into screenshots, not the subject.
const EDGE_SPECK_SHARE = 0.05;
const OPAQUE_ALPHA = 8;
const PNG = "image/png";

const clampIndex = (value, size) => Math.min(size - 1, Math.max(0, Math.round(value)));

function squaredDistance(data, offset, r, g, b) {
	const dr = data[offset] - r;
	const dg = data[offset + 1] - g;
	const db = data[offset + 2] - b;
	return dr * dr + dg * dg + db * db;
}

function nearestSeedSquared(data, offset, seeds) {
	let best = Infinity;
	for (let index = 0; index < seeds.length; index += 3) {
		const distance = squaredDistance(data, offset, seeds[index], seeds[index + 1], seeds[index + 2]);
		if (distance < best) best = distance;
	}
	return best;
}

function borderOffsets(width, height, stride = Math.max(1, Math.round(Math.min(width, height) / 64))) {
	const pixels = [];
	for (let x = 0; x < width; x += stride) pixels.push(x, (height - 1) * width + x);
	for (let y = 0; y < height; y += stride) pixels.push(y * width, y * width + width - 1);
	return pixels.map((pixel) => pixel * 4);
}

/** Seed colours (flat RGB triples) and byte offsets where growth starts. */
export function borderSeeds(pixels, points = null) {
	const { data, width, height } = pixels;
	if (Array.isArray(points) && points.length) {
		const seeds = [];
		const starts = [];
		for (const point of points) {
			const offset = (clampIndex(point.y, height) * width + clampIndex(point.x, width)) * 4;
			seeds.push(data[offset], data[offset + 1], data[offset + 2]);
			starts.push(offset);
		}
		return { seeds, starts };
	}
	const starts = borderOffsets(width, height);
	// Group by the top four bits of each channel; each group remembers one
	// colour it really saw, so a seed is never an invented average.
	const groups = new Map();
	for (const offset of starts) {
		const key = ((data[offset] >> 4) << 8) | ((data[offset + 1] >> 4) << 4) | (data[offset + 2] >> 4);
		const group = groups.get(key);
		if (group) group.count += 1;
		else groups.set(key, { count: 1, offset });
	}
	let largest = 0;
	for (const group of groups.values()) largest = Math.max(largest, group.count);
	const seeds = [];
	for (const group of groups.values()) {
		if (group.count < largest * SEED_SHARE) continue;
		seeds.push(data[group.offset], data[group.offset + 1], data[group.offset + 2]);
	}
	return { seeds, starts };
}

/** The background region as a new mask; `within` fences where it may grow. */
export function backgroundMask(pixels, { points = null, tolerance = 0.18, within = null } = {}) {
	const { data, width, height } = pixels;
	const count = width * height;
	const mask = new Uint8Array(count);
	if (!count) return mask;
	const { seeds, starts } = borderSeeds(pixels, points);
	if (!seeds.length) return mask;
	const global = tolerance * MAX_COLOUR_DISTANCE;
	const globalSquared = global * global;
	const localSquared = (global * LOCAL_SHARE) ** 2;
	const allowed = (pixel) => !within || within[pixel];
	const queue = new Int32Array(count);
	let tail = 0;
	for (const offset of starts) {
		const pixel = offset >> 2;
		if (mask[pixel] || !allowed(pixel)) continue;
		if (nearestSeedSquared(data, offset, seeds) > globalSquared) continue;
		mask[pixel] = 1;
		queue[tail++] = pixel;
	}
	const visit = (from, to) => {
		if (mask[to] || !allowed(to)) return;
		const offset = to * 4;
		const joins = data[offset + 3] === 0
			|| (squaredDistance(data, offset, data[from * 4], data[from * 4 + 1], data[from * 4 + 2]) <= localSquared
				&& nearestSeedSquared(data, offset, seeds) <= globalSquared);
		if (!joins) return;
		mask[to] = 1;
		queue[tail++] = to;
	};
	for (let head = 0; head < tail; head += 1) {
		const pixel = queue[head];
		const x = pixel % width;
		if (x > 0) visit(pixel, pixel - 1);
		if (x < width - 1) visit(pixel, pixel + 1);
		if (pixel >= width) visit(pixel, pixel - width);
		if (pixel < count - width) visit(pixel, pixel + width);
	}
	return mask;
}

/** Fills a disc of the paint layer with `value`; returns how many cells changed. */
export function paintMask(paint, size, { x, y, radius, value = 1 }) {
	const { width, height } = size;
	const cx = Math.round(x);
	const cy = Math.round(y);
	const r = Math.max(0.5, radius);
	const reach = Math.floor(r);
	let changed = 0;
	for (let row = Math.max(0, cy - reach); row <= Math.min(height - 1, cy + reach); row += 1) {
		for (let column = Math.max(0, cx - reach); column <= Math.min(width - 1, cx + reach); column += 1) {
			if ((column - cx) ** 2 + (row - cy) ** 2 > r * r) continue;
			const cell = row * width + column;
			if (paint[cell] === value) continue;
			paint[cell] = value;
			changed += 1;
		}
	}
	return changed;
}

/** A copy of `auto` with the paint layer (possibly coarser) laid over it. */
export function combineMask(auto, paint, info = {}) {
	const out = Uint8Array.from(auto);
	if (!paint) return out;
	const { width, height } = info;
	const paintWidth = info.paintWidth ?? width;
	const paintHeight = info.paintHeight ?? height;
	for (let y = 0; y < height; y += 1) {
		const paintRow = Math.min(paintHeight - 1, Math.floor((y * paintHeight) / height)) * paintWidth;
		for (let x = 0; x < width; x += 1) {
			const cell = paint[paintRow + Math.min(paintWidth - 1, Math.floor((x * paintWidth) / width))];
			if (cell > 0) out[y * width + x] = 1;
			else if (cell < 0) out[y * width + x] = 0;
		}
	}
	return out;
}

const AXES = [[1, 0], [-1, 0], [0, 1], [0, -1]];

// One pass of rim trim: a kept pixel facing the background on one side goes,
// but only when three kept pixels back it up on the other side, so strips up
// to three pixels thick survive while solid masses lose their halo.
function trimRim(mask, width, height) {
	const out = Uint8Array.from(mask);
	const kept = (x, y) => x >= 0 && y >= 0 && x < width && y < height && !mask[y * width + x];
	for (let y = 0; y < height; y += 1) {
		for (let x = 0; x < width; x += 1) {
			if (!kept(x, y)) continue;
			for (const [dx, dy] of AXES) {
				if (kept(x - dx, y - dy)) continue;
				if (kept(x + dx, y + dy) && kept(x + 2 * dx, y + 2 * dy) && kept(x + 3 * dx, y + 3 * dy)) {
					out[y * width + x] = 1;
					break;
				}
			}
		}
	}
	return out;
}

function featherAlpha(alpha, width, height) {
	const out = new Float64Array(alpha.length);
	for (let y = 0; y < height; y += 1) {
		for (let x = 0; x < width; x += 1) {
			const pixel = y * width + x;
			let sum = alpha[pixel];
			let n = 1;
			if (x > 0) { sum += alpha[pixel - 1]; n += 1; }
			if (x < width - 1) { sum += alpha[pixel + 1]; n += 1; }
			if (y > 0) { sum += alpha[pixel - width]; n += 1; }
			if (y < height - 1) { sum += alpha[pixel + width]; n += 1; }
			// A uniform interior keeps its exact value instead of picking up
			// floating-point drift from the mean.
			const mean = sum / n;
			out[pixel] = mean === alpha[pixel] ? alpha[pixel] : mean;
		}
	}
	return out;
}

// Clears small opaque groups that touch the frame edge; returns how many
// pixels it cleared.
function clearEdgeSpecks(data, width, height) {
	const count = width * height;
	const seen = new Uint8Array(count);
	const stack = [];
	const group = [];
	const limit = count * EDGE_SPECK_SHARE;
	const solid = (pixel) => data[pixel * 4 + 3] >= OPAQUE_ALPHA;
	let cleared = 0;
	// Every border pixel can start a group, not just the sampled ones.
	for (const start of borderOffsets(width, height, 1).map((offset) => offset >> 2)) {
		if (seen[start] || !solid(start)) continue;
		seen[start] = 1;
		stack.push(start);
		group.length = 0;
		while (stack.length) {
			const pixel = stack.pop();
			group.push(pixel);
			const x = pixel % width;
			const next = [x > 0 && pixel - 1, x < width - 1 && pixel + 1, pixel >= width && pixel - width, pixel < count - width && pixel + width];
			for (const neighbour of next) {
				if (neighbour === false || seen[neighbour] || !solid(neighbour)) continue;
				seen[neighbour] = 1;
				stack.push(neighbour);
			}
		}
		if (group.length >= limit) continue;
		for (const pixel of group) data[pixel * 4 + 3] = 0;
		cleared += group.length;
	}
	return cleared;
}

/** Applies a mask to a copy of the picture: rim trim, alpha, feather, edge clean-up. */
export function applyMask(pixels, mask, { shrink = 1, feather = 1 } = {}) {
	const { width, height } = pixels;
	const data = new Uint8ClampedArray(pixels.data);
	const count = width * height;
	if (!count) return { data, width, height, removed: 0 };
	let trimmed = mask;
	for (let pass = 0; pass < Math.round(shrink); pass += 1) trimmed = trimRim(trimmed, width, height);
	let alpha = new Float64Array(count);
	let removed = 0;
	for (let pixel = 0; pixel < count; pixel += 1) {
		if (trimmed[pixel]) removed += 1;
		else alpha[pixel] = data[pixel * 4 + 3];
	}
	for (let pass = 0; pass < Math.round(feather); pass += 1) alpha = featherAlpha(alpha, width, height);
	for (let pixel = 0; pixel < count; pixel += 1) data[pixel * 4 + 3] = Math.round(alpha[pixel]);
	removed += clearEdgeSpecks(data, width, height);
	return { data, width, height, removed };
}

/** Grows (or takes) a mask and applies it. */
export function removeBackground(pixels, { points = null, tolerance = 0.18, shrink = 1, feather = 1, mask = null } = {}) {
	const used = mask ?? backgroundMask(pixels, { points, tolerance });
	return applyMask(pixels, used, { shrink, feather });
}

/** The tightest box around pixels at least `threshold` opaque, or null. */
export function opaqueBounds(pixels, threshold = OPAQUE_ALPHA) {
	const { data, width, height } = pixels;
	let left = width;
	let top = height;
	let right = -1;
	let bottom = -1;
	for (let y = 0; y < height; y += 1) {
		for (let x = 0; x < width; x += 1) {
			if (data[(y * width + x) * 4 + 3] < threshold) continue;
			if (x < left) left = x;
			if (x > right) right = x;
			if (y < top) top = y;
			bottom = y;
		}
	}
	if (right < 0) return null;
	return { x: left, y: top, width: right - left + 1, height: bottom - top + 1 };
}

/** The box's rows copied into a new pixel object; the box is trusted. */
export function cropPixels(pixels, box) {
	const data = new Uint8ClampedArray(box.width * box.height * 4);
	const rowBytes = box.width * 4;
	for (let row = 0; row < box.height; row += 1) {
		const from = ((box.y + row) * pixels.width + box.x) * 4;
		data.set(pixels.data.subarray(from, from + rowBytes), row * rowBytes);
	}
	return { data, width: box.width, height: box.height };
}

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
	const { width, height } = size;
	const data = new Uint8ClampedArray(width * height * 4);
	for (let pixel = 0; pixel < width * height; pixel += 1) {
		const shade = mask[pixel] ? 255 : 0;
		data[pixel * 4] = shade;
		data[pixel * 4 + 1] = shade;
		data[pixel * 4 + 2] = shade;
		data[pixel * 4 + 3] = 255;
	}
	return encodePng(data, width, height, makeCanvas);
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
	const { data, width, height } = await decodePixels(asset, deps);
	const mask = new Uint8Array(width * height);
	for (let pixel = 0; pixel < mask.length; pixel += 1) mask[pixel] = data[pixel * 4] > 127 ? 1 : 0;
	return { mask, width, height };
}

/** Cuts the background out of an image asset into a new PNG asset. */
export async function cutOutBackground(asset, options = {}, deps = {}) {
	if (!asset || !asset.bytes) throw new TypeError("cutOutBackground needs an asset record with bytes.");
	const { subtle = globalThis.crypto?.subtle, makeCanvas = defaultCanvas } = deps;
	const source = await decodePixels(asset, deps);
	const { width, height } = source;
	const { mask, paint, shrink = 1, feather = 1, trim } = options;
	if (mask && mask.length !== width * height) throw new Error("That mask was made for a different picture.");
	const grown = mask ?? backgroundMask(source, options);
	const combined = combineMask(grown, paint ?? null, {
		width,
		height,
		paintWidth: options.paintWidth ?? width,
		paintHeight: options.paintHeight ?? height,
	});
	const applied = applyMask(source, combined, { shrink, feather });
	const box = opaqueBounds(applied, OPAQUE_ALPHA);
	if (!box) throw new Error("That removed the whole picture; try a lower tolerance.");
	const result = trim === false ? applied : cropPixels(applied, box);
	const bytes = await encodePng(result.data, result.width, result.height, makeCanvas);
	const id = await assetIdForBytes(bytes, subtle);
	const record = normalizeAsset({ id, type: PNG, width: result.width, height: result.height, bytes, name: asset.name });
	if (!record) throw new Error("The cutout could not be stored as a picture.");
	return {
		asset: record,
		heightScale: height ? result.height / height : 1,
		removed: applied.removed / (width * height),
	};
}
