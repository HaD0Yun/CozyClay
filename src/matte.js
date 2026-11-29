/**
 * Background removal: the step that turns a photo into a cutout.
 *
 * A card's shape is its transparency. A photo imported as-is shows up as a
 * rectangle of its own background, and that reads as a mistake, so the
 * background has to go before the picture can be a set piece.
 *
 * This is the cheap, offline half of the job (issue #17 P2): a region grows
 * inward from the frame's edges and whatever it reaches is dropped. It cannot
 * cut a subject out of a busy scene — that is the model-backed half (P3), which
 * needs a segmentation model behind a server-side runner — but it is exact on the
 * pictures previs actually uses: a product shot, a prop on a sweep, anything
 * shot against a wall.
 *
 * Two rules make it hold on real photos:
 * - growth is LOCAL: a pixel joins when it is close to the pixel it grew
 *   from, so a shaded wall is one region. A global threshold either stops
 *   part-way down the shading or eats the subject.
 * - growth is BOUNDED by the seed colours: a chain of small steps cannot walk
 *   across a soft edge into the subject.
 *
 * Everything here is pure. `cutOutBackground` at the bottom is the browser
 * glue, with every browser API injected — the same seam `importImageFile` uses.
 */
import { assetIdForBytes, normalizeAsset } from "./scene-assets.js";

// sqrt(3) * 255: the largest possible RGB distance.
const MAX_DISTANCE = 441.67;
const LOCAL_SHARE = 0.42;
const DOMINANT_SHARE = 0.2;
const NEIGHBOURS = [[1, 0], [-1, 0], [0, 1], [0, -1]];

function clampIndex(value, size) {
	return Math.min(size - 1, Math.max(0, Math.round(value)));
}

function nearestSeedDistance2(data, offset, seeds) {
	let best = Infinity;
	for (let s = 0; s < seeds.length; s += 3) {
		const dr = data[offset] - seeds[s];
		const dg = data[offset + 1] - seeds[s + 1];
		const db = data[offset + 2] - seeds[s + 2];
		const d2 = dr * dr + dg * dg + db * db;
		if (d2 < best) best = d2;
	}
	return best;
}

function distance2(data, a, b) {
	const dr = data[a] - data[b];
	const dg = data[a + 1] - data[b + 1];
	const db = data[a + 2] - data[b + 2];
	return dr * dr + dg * dg + db * db;
}

/**
 * The reference background colours and the places growth begins. With
 * `points`, those pixels are both. Otherwise the frame border is sampled and
 * only its dominant colours become seeds: a subject standing on the bottom
 * edge touches the border, and its minority colour must not become a seed.
 * `starts` are byte offsets into `data`.
 */
export function borderSeeds({ data, width, height }, points = null) {
	if (Array.isArray(points) && points.length) {
		const seeds = new Float64Array(points.length * 3);
		const starts = [];
		points.forEach((point, n) => {
			const offset = (clampIndex(point.y, height) * width + clampIndex(point.x, width)) * 4;
			seeds[n * 3] = data[offset];
			seeds[n * 3 + 1] = data[offset + 1];
			seeds[n * 3 + 2] = data[offset + 2];
			starts.push(offset);
		});
		return { seeds, starts };
	}
	const step = Math.max(1, Math.round(Math.min(width, height) / 64));
	const bins = new Map();
	const starts = [];
	const sample = (x, y) => {
		const offset = (clampIndex(y, height) * width + clampIndex(x, width)) * 4;
		starts.push(offset);
		const key = ((data[offset] >> 4) << 8) | ((data[offset + 1] >> 4) << 4) | (data[offset + 2] >> 4);
		const bin = bins.get(key);
		if (bin) bin.count += 1;
		else bins.set(key, { count: 1, r: data[offset], g: data[offset + 1], b: data[offset + 2] });
	};
	for (let x = 0; x < width; x += step) {
		sample(x, 0);
		sample(x, height - 1);
	}
	for (let y = 0; y < height; y += step) {
		sample(0, y);
		sample(width - 1, y);
	}
	const ranked = [...bins.values()].sort((a, b) => b.count - a.count);
	const floor = ranked.length ? ranked[0].count * DOMINANT_SHARE : 0;
	const kept = ranked.filter((bin) => bin.count >= floor);
	const seeds = new Float64Array(kept.length * 3);
	kept.forEach((bin, n) => {
		seeds[n * 3] = bin.r;
		seeds[n * 3 + 1] = bin.g;
		seeds[n * 3 + 2] = bin.b;
	});
	return { seeds, starts };
}

/**
 * The background region as a per-pixel array, 1 = background. It floods
 * 4-connected from the starts; a pixel joins when it is close to the pixel it
 * is reached from (local) and close to some seed colour (global). An already
 * transparent pixel always counts as background. `within`, when given, fences
 * the growth: pixels outside it are never marked.
 */
export function backgroundMask(pixels, { points = null, tolerance = 0.18, within = null } = {}) {
	const { data, width, height } = pixels;
	const total = width * height;
	const mask = new Uint8Array(total);
	if (!total) return mask;
	const { seeds, starts } = borderSeeds(pixels, points);
	if (!seeds.length) return mask;
	const globalRadius = tolerance * MAX_DISTANCE;
	const localRadius = LOCAL_SHARE * globalRadius;
	const global2 = globalRadius * globalRadius;
	const local2 = localRadius * localRadius;
	const stack = [];
	for (const offset of starts) {
		const index = offset >> 2;
		if (mask[index] || (within && !within[index])) continue;
		if (nearestSeedDistance2(data, offset, seeds) > global2) continue;
		mask[index] = 1;
		stack.push(index);
	}
	while (stack.length) {
		const index = stack.pop();
		const x = index % width;
		const y = (index / width) | 0;
		for (const [dx, dy] of NEIGHBOURS) {
			const nx = x + dx;
			const ny = y + dy;
			if (nx < 0 || ny < 0 || nx >= width || ny >= height) continue;
			const next = ny * width + nx;
			if (mask[next] || (within && !within[next])) continue;
			const offset = next * 4;
			const joins = data[offset + 3] === 0
				|| (distance2(data, offset, index * 4) <= local2 && nearestSeedDistance2(data, offset, seeds) <= global2);
			if (!joins) continue;
			mask[next] = 1;
			stack.push(next);
		}
	}
	return mask;
}

/**
 * Paints a filled disc into a correction layer and returns how many cells
 * changed. 1 means "this is background after all", -1 "put it back". The
 * layer stays apart from the automatic mask so the tolerance can be re-run
 * without losing strokes.
 */
export function paintMask(paint, { width, height }, { x, y, radius, value = 1 }) {
	const cx = Math.round(x);
	const cy = Math.round(y);
	const r = Math.max(0.5, radius);
	const reach = Math.ceil(r);
	const r2 = r * r;
	let changed = 0;
	for (let py = Math.max(0, cy - reach); py <= Math.min(height - 1, cy + reach); py += 1) {
		for (let px = Math.max(0, cx - reach); px <= Math.min(width - 1, cx + reach); px += 1) {
			if ((px - cx) ** 2 + (py - cy) ** 2 > r2) continue;
			const index = py * width + px;
			if (paint[index] === value) continue;
			paint[index] = value;
			changed += 1;
		}
	}
	return changed;
}

/**
 * The automatic mask with the paint layer laid over it: a positive stroke
 * makes background, a negative one keeps. The paint layer may be smaller than
 * the mask (a preview a few hundred pixels wide); it is scaled up by nearest
 * lower cell. Never mutates `auto`.
 */
export function combineMask(auto, paint, { width, height, paintWidth = width, paintHeight = height } = {}) {
	const out = new Uint8Array(auto);
	if (!paint) return out;
	for (let y = 0; y < height; y += 1) {
		const row = Math.min(paintHeight - 1, Math.floor((y * paintHeight) / height));
		for (let x = 0; x < width; x += 1) {
			const column = Math.min(paintWidth - 1, Math.floor((x * paintWidth) / width));
			const stroke = paint[row * paintWidth + column];
			if (stroke > 0) out[y * width + x] = 1;
			else if (stroke < 0) out[y * width + x] = 0;
		}
	}
	return out;
}

/**
 * Turns a mask into transparency: erode the fringe, soften the boundary,
 * write the alpha. Kept apart from the growth so the editor can show a mask,
 * let someone paint on it, and only then pay for the pixels.
 */
/**
 * Edge-line cleanup: screenshot imports often carry a thin frame-line baked
 * into the picture (a window border, a card edge) — a stroke the seed colours
 * never claimed, so the mask grows around it and shrink only eats the rim
 * beside it. Such a line is recognizable: it survives the mask, touches a
 * picture edge, and is small next to the frame. Any kept component with all
 * three marks is folded back into the background before the cut is written.
 */
function dropEdgeLines(data, width, height) {
	const total = width * height;
	const visited = new Uint8Array(total);
	const stack = [];
	let changed = 0;
	for (let i = 0; i < total; i += 1) {
		if (data[i * 4 + 3] < 8 || visited[i]) continue;
		stack.length = 0;
		stack.push(i);
		visited[i] = 1;
		const members = [];
		let touchesEdge = false;
		while (stack.length) {
			const index = stack.pop();
			members.push(index);
			const x = index % width;
			const y = (index / width) | 0;
			if (x === 0 || y === 0 || x === width - 1 || y === height - 1) touchesEdge = true;
			for (const [dx, dy] of [[1, 0], [-1, 0], [0, 1], [0, -1]]) {
				const nx = x + dx;
				const ny = y + dy;
				if (nx < 0 || ny < 0 || nx >= width || ny >= height) continue;
				const ni = ny * width + nx;
				if (!visited[ni] && data[ni * 4 + 3] >= 8) {
					visited[ni] = 1;
					stack.push(ni);
				}
			}
		}
		// a kept component that touches the frame edge and stays tiny relative
		// to the picture is a baked-in border line, not a subject
		if (touchesEdge && members.length < total * 0.05) {
			for (const index of members) {
				data[index * 4 + 3] = 0;
				changed += 1;
			}
		}
	}
	return changed;
}

function trimFringe(mask, width, height) {
	const next = new Uint8Array(mask);
	const kept = (x, y) => x >= 0 && y >= 0 && x < width && y < height && !mask[y * width + x];
	for (let y = 0; y < height; y += 1) {
		for (let x = 0; x < width; x += 1) {
			if (mask[y * width + x]) continue;
			for (const [dx, dy] of NEIGHBOURS) {
				if (kept(x + dx, y + dy)) continue;
				if (kept(x - dx, y - dy) && kept(x - 2 * dx, y - 2 * dy) && kept(x - 3 * dx, y - 3 * dy)) {
					next[y * width + x] = 1;
					break;
				}
			}
		}
	}
	return next;
}

function featherAlpha(alpha, width, height) {
	const next = new Float32Array(alpha);
	for (let y = 0; y < height; y += 1) {
		for (let x = 0; x < width; x += 1) {
			const index = y * width + x;
			let sum = alpha[index];
			let count = 1;
			for (const [dx, dy] of NEIGHBOURS) {
				const nx = x + dx;
				const ny = y + dy;
				if (nx < 0 || ny < 0 || nx >= width || ny >= height) continue;
				sum += alpha[ny * width + nx];
				count += 1;
			}
			const mean = sum / count;
			if (mean !== alpha[index]) next[index] = mean;
		}
	}
	return next;
}

export function applyMask(pixels, mask, { shrink = 1, feather = 1 } = {}) {
	const { width, height } = pixels;
	const data = new Uint8ClampedArray(pixels.data);
	const total = width * height;
	if (!total) return { data, width, height, removed: 0 };
	// A photographed edge is a blend of subject and wall that the growth
	// cannot take, and left alone it rings the cutout as an outline. Blind
	// erosion would delete hair, branches, chair legs and antennas, so a pixel
	// goes only when it has three kept pixels behind it: masses lose one pixel
	// of rim, anything up to three pixels thick stays whole.
	let current = mask;
	for (let pass = 0; pass < Math.round(shrink); pass += 1) current = trimFringe(current, width, height);
	let removed = 0;
	let alpha = new Float32Array(total);
	for (let i = 0; i < total; i += 1) {
		if (current[i]) removed += 1;
		else alpha[i] = data[i * 4 + 3];
	}
	// A uniform interior is left exactly as it was: a solid subject must not
	// become see-through, only its boundary softens.
	for (let pass = 0; pass < Math.round(feather); pass += 1) alpha = featherAlpha(alpha, width, height);
	for (let i = 0; i < total; i += 1) data[i * 4 + 3] = Math.round(alpha[i]);
	// A line baked into the picture (a screenshot's window border) survives
	// both the growth and the rim trim: it is not the wall's colour, and it is
	// not a blended rim. Fold any such edge-touching sliver into the cut.
	removed += dropEdgeLines(data, width, height);

	return { data, width, height, removed };
}

/**
 * The one-shot path: grow the background (or take the given `mask` as is)
 * and cut it. `tolerance` (0-1) is the one control a person needs; it scales
 * both the seed bound and the local step. `shrink` eats the fringe that
 * survives; `feather` softens the edge so it does not read as a scissor line.
 */
export function removeBackground(pixels, { points = null, tolerance = 0.18, shrink = 1, feather = 1, mask = null } = {}) {
	const region = mask ?? backgroundMask(pixels, { points, tolerance });
	return applyMask(pixels, region, { shrink, feather });
}

/**
 * The tightest box around every pixel at least `threshold` opaque, or null
 * when there is none.
 */
export function opaqueBounds({ data, width, height }, threshold = 8) {
	let x0 = width;
	let y0 = height;
	let x1 = -1;
	let y1 = -1;
	for (let y = 0; y < height; y += 1) {
		for (let x = 0; x < width; x += 1) {
			if (data[(y * width + x) * 4 + 3] < threshold) continue;
			if (x < x0) x0 = x;
			if (x > x1) x1 = x;
			if (y < y0) y0 = y;
			if (y > y1) y1 = y;
		}
	}
	if (x1 < 0) return null;
	return { x: x0, y: y0, width: x1 - x0 + 1, height: y1 - y0 + 1 };
}

/**
 * Cropping the empty margin is not tidiness. A card's width comes from its
 * picture's aspect, so a dead transparent margin makes the card wider than
 * its subject and lifts the subject off the floor.
 */
export function cropPixels({ data, width }, box) {
	const out = new Uint8ClampedArray(box.width * box.height * 4);
	for (let row = 0; row < box.height; row += 1) {
		const from = ((box.y + row) * width + box.x) * 4;
		out.set(data.subarray(from, from + box.width * 4), row * box.width * 4);
	}
	return { data: out, width: box.width, height: box.height };
}

function defaultCanvas(width, height) {
	if (typeof OffscreenCanvas === "undefined") throw new Error("This browser cannot edit images: OffscreenCanvas is unavailable.");
	return new OffscreenCanvas(width, height);
}

/**
 * A card keeps two things: the untouched photo and the region decided to be
 * background. The second has to survive a reload too, and the asset store
 * already keeps pictures, so the mask is written as one: white means "this
 * goes". PNG compresses the flat regions well.
 */
export async function encodeMask(mask, { width, height }, { makeCanvas = defaultCanvas } = {}) {
	const canvas = makeCanvas(width, height);
	const context = canvas.getContext("2d");
	if (!context) throw new Error("Cannot store a selection: no 2D context.");
	const rgba = new Uint8ClampedArray(width * height * 4);
	for (let i = 0; i < width * height; i += 1) {
		const value = mask[i] ? 255 : 0;
		rgba[i * 4] = value;
		rgba[i * 4 + 1] = value;
		rgba[i * 4 + 2] = value;
		rgba[i * 4 + 3] = 255;
	}
	context.putImageData(new ImageData(rgba, width, height), 0, 0);
	const blob = await canvas.convertToBlob({ type: "image/png" });
	return blob.arrayBuffer();
}

/**
 * The mask as an asset record, addressed by its bytes like any picture.
 */
export async function maskAsset(mask, { width, height, name = "matte" }, deps = {}) {
	const bytes = await encodeMask(mask, { width, height }, deps);
	const id = await assetIdForBytes(bytes, deps.subtle ?? globalThis.crypto?.subtle);
	const record = normalizeAsset({ id, type: "image/png", width, height, bytes, name });
	if (!record) throw new Error("The selection could not be stored.");
	return record;
}

/**
 * Reads a stored mask back: a pixel is background when its red channel is
 * bright.
 */
export async function decodeMask(asset, { createBitmap = globalThis.createImageBitmap, makeCanvas = defaultCanvas } = {}) {
	const bitmap = await createBitmap(new Blob([asset.bytes], { type: asset.type }));
	try {
		const { width, height } = bitmap;
		const context = makeCanvas(width, height).getContext("2d", { willReadFrequently: true });
		if (!context) throw new Error("Cannot read a selection: no 2D context.");
		context.drawImage(bitmap, 0, 0);
		const { data } = context.getImageData(0, 0, width, height);
		const mask = new Uint8Array(width * height);
		for (let i = 0; i < mask.length; i += 1) mask[i] = data[i * 4] > 127 ? 1 : 0;
		return { mask, width, height };
	} finally {
		bitmap.close?.();
	}
}

/**
 * Cuts the background out of an image asset and stores the result as a NEW
 * asset (always PNG, it carries alpha). The original is not edited: assets
 * are addressed by their bytes, and keeping it makes the cut undoable.
 * `heightScale` lets the caller keep the subject the same size in metres
 * after the trim; `removed` is the share of the frame that went.
 */
export async function cutOutBackground(asset, options = {}, { subtle = globalThis.crypto?.subtle, createBitmap = globalThis.createImageBitmap, makeCanvas = defaultCanvas } = {}) {
	if (!asset || !asset.bytes) throw new TypeError("cutOutBackground needs an asset record");
	if (typeof createBitmap !== "function") throw new Error("This browser cannot decode images: createImageBitmap is unavailable.");
	const bitmap = await createBitmap(new Blob([asset.bytes], { type: asset.type }));
	try {
		const { width, height } = bitmap;
		const context = makeCanvas(width, height).getContext("2d", { willReadFrequently: true });
		if (!context) throw new Error("Cannot edit images: no 2D context.");
		context.drawImage(bitmap, 0, 0);
		const pixels = context.getImageData(0, 0, width, height);
		if (options.mask && options.mask.length !== width * height) throw new Error("That selection belongs to a different picture.");
		const mask = combineMask(options.mask ?? backgroundMask(pixels, options), options.paint ?? null, {
			width, height, paintWidth: options.paintWidth, paintHeight: options.paintHeight,
		});
		const cut = applyMask(pixels, mask, options);
		const box = opaqueBounds(cut);
		if (!box) throw new Error("That removed the whole picture; try a lower tolerance.");
		const result = options.trim === false ? cut : cropPixels(cut, box);
		const canvas = makeCanvas(result.width, result.height);
		const out = canvas.getContext("2d");
		if (!out) throw new Error("Cannot edit images: no 2D context.");
		out.putImageData(new ImageData(result.data, result.width, result.height), 0, 0);
		const blob = await canvas.convertToBlob({ type: "image/png" });
		const bytes = await blob.arrayBuffer();
		const record = normalizeAsset({ id: await assetIdForBytes(bytes, subtle), type: "image/png", width: result.width, height: result.height, bytes, name: asset.name });
		if (!record) throw new Error("The cut picture could not be stored.");
		return { asset: record, heightScale: result.height / (height || 1), removed: cut.removed / (width * height) };
	} finally {
		bitmap.close?.();
	}
}
