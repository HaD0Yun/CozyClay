// The depth plate a shot hands on (the depth video, the depth still): which distances its greys cover, how the relief
// of a surface is kept, and how soft its edges are. The pass itself is drawn by render-passes.js.
//
// One 8-bit plate must hold both a nearby subject and a distant skyline. Survey the camera's full log depth
// in half floats (0 sky, 1 at the lens), then fit a single tone curve for the export and enhance local relief.
// Renderers without half-float read-back use a second draw over the surveyed range in 8 bits.
import { cameraDepthRange, DEPTH_FLOOR, greyDistance, renderPass } from "./render-passes.js";

// How soft the edges of a depth plate are: the sigma of a gaussian in pixels of a 1080-high frame. A plate with hard
// steps tells whatever reads it that every edge of a blocking figure is exact; this lets them give a little.
export const DEPTH_SOFTEN_PX = 0.6;
/** The pass a plate is made from (renderPass options). */
export const PLATE_PASS = Object.freeze({ depthCurve: "ratio", precise: true });

const BINS = 1024, CLIP = 0.01, SURVEYED = 120;
// Keep some of the full log ramp for small objects beyond the fitted percentiles.
const FULL_RANGE = 0.125, TONE_BY_SURFACE = 0.375;
// RELIEF: how many times its size in the tone curve a surface's own relief is added on top. RELIEF_REACH: how far apart
// (as a share of the ratio span) two pixels may stand and still be one surface. RELIEF_SPAN: the neighbourhood a
// surface's level is read from, as a share of the frame height.
const RELIEF = 3, RELIEF_REACH = 0.02, RELIEF_SPAN = 0.045, STEP = 4;

let halves = null;
/** Every half float as a number, by its 16 bits. */
function halfFloats() {
	if (halves) return halves;
	halves = new Float32Array(65536);
	for (let bits = 0; bits < 65536; bits += 1) {
		const exponent = (bits >> 10) & 31, mantissa = bits & 1023, sign = bits & 32768 ? -1 : 1;
		halves[bits] = exponent === 0 ? sign * 2 ** -14 * (mantissa / 1024) : exponent === 31 ? 0 : sign * 2 ** (exponent - 15) * (1 + mantissa / 1024);
	}
	return halves;
}

/** Count one pre-pass frame's greys into `counts` (256 bins), every 16th pixel. */
function countDepthGreys(depth, counts = new Uint32Array(256)) {
	for (let index = 0; index < depth.length; index += 64) counts[depth[index]] += 1;
	return counts;
}

/** Fit the 8-bit pass to the visible surfaces. For log depth retain even small distant buildings.
 * Samples below the log floor come from edges mixed with the sky. */
function depthRangeFromCounts(counts, { near, far }, curve) {
	let low = curve === "log" ? DEPTH_FLOOR : 1, high = 255;
	let total = 0;
	for (let grey = low; grey < 256; grey += 1) total += counts[grey];
	if (!total) return { near, far };
	const farThreshold = curve === "log" ? 1 : total * CLIP;
	for (let seen = counts[low]; seen < farThreshold && low < 255;) seen += counts[low += 1];
	for (let seen = counts[high]; seen < total * CLIP && high > low;) seen += counts[high -= 1];
	const nearest = Math.max(near, greyDistance(high + 0.5, near, far, curve)), farthest = Math.max(greyDistance(low - 0.5, near, far, curve), nearest * 1.01);
	const give = (farthest / nearest) ** 0.05;
	return { near: Math.max(near, nearest / give), far: Math.min(far, farthest * give) };
}

/** The range of a depth video drawn with one curve straight into 8 bits ("linear", "inverse", and "log" where the
 * renderer reads no half floats back): one pre-pass over its frames. `draw(frame)` answers that frame's pre-pass from
 * the camera's near to far plane; `after(frame)` is the caller's own step between two frames. */
export async function depthRangeOverFrames(startFrame, endFrame, camera, curve, draw, after = null) {
	const range = cameraDepthRange(camera);
	const counts = new Uint32Array(256);
	for (let frame = startFrame; frame <= endFrame; frame += 1) {
		countDepthGreys(draw(frame), counts);
		await after?.(frame);
	}
	return depthRangeFromCounts(counts, range, curve);
}

/** A per-frame decorator for offscreen-export: `(frame, rgba) => rgba`, the grey under a gaussian of `sigma` pixels. */
export function createDepthSoftener(width, height, sigma) {
	const radius = Math.max(1, Math.ceil(sigma * 3)), count = width * height;
	const kernel = Float32Array.from({ length: radius + 1 }, (_, k) => Math.exp(-(k * k) / (2 * sigma * sigma)));
	const sum = 2 * kernel.reduce((a, b) => a + b, 0) - kernel[0];
	const across = new Float32Array(count), row = new Float32Array(width), out = new Uint8ClampedArray(count * 4);
	// Read contiguous rows in both directions. Only the red channel carries depth.
	return (frame, rgba) => {
		for (let y = 0; y < height; y += 1) {
			const base = y * width;
			for (let x = 0; x < width; x += 1) {
				let acc = rgba[(base + x) * 4];
				for (let k = 1; k <= radius; k += 1) {
					acc += kernel[k] * (rgba[(base + Math.max(x - k, 0)) * 4] + rgba[(base + Math.min(x + k, width - 1)) * 4]);
				}
				across[base + x] = acc / sum;
			}
		}
		for (let y = 0; y < height; y += 1) {
			const base = y * width;
			row.set(across.subarray(base, base + width));
			for (let k = 1; k <= radius; k += 1) {
				const a = Math.max(y - k, 0) * width, b = Math.min(y + k, height - 1) * width;
				for (let x = 0; x < width; x += 1) row[x] += kernel[k] * (across[a + x] + across[b + x]);
			}
			for (let x = 0; x < width; x += 1) {
				const i = (base + x) * 4;
				out[i] = out[i + 1] = out[i + 2] = row[x] / sum;
				out[i + 3] = 255;
			}
		}
		return out;
	};
}

/** The plate maker of one shot. survey(half) counts a pre-pass frame (the half-float read-back of PLATE_PASS), settle()
 * makes the shot's tone curve from the counts, bytes(half) answers a frame's plate as RGBA bytes in the read-back's row order. */
function createDepthPlate(width, height) {
	const count = width * height, table = halfFloats(), counts = new Float64Array(BINS), tones = new Float32Array(0x3c01);
	const lw = Math.ceil(width / STEP), lh = Math.ceil(height / STEP), low = new Float32Array(lw * lh), across = new Float32Array(lw * lh), level = new Float32Array(lw * lh), inside = new Uint8Array(lw * lh);
	const near = new Float32Array(count), grey = new Uint8ClampedArray(count * 4), soften = createDepthSoftener(width, height, (DEPTH_SOFTEN_PX * height) / 1080);
	const radius = Math.max(2, Math.round((RELIEF_SPAN * height) / STEP / 2)), beside = Float32Array.from({ length: radius + 1 }, (_, k) => Math.exp(-(k * k) / (2 * (radius / 2) ** 2)));
	// how much two pixels a given step of nearness apart are one surface: a table over 0 .. 4 reaches
	const same = Float32Array.from({ length: 257 }, (_, i) => (i === 256 ? 0 : Math.exp(-((i / 64) ** 2) / 2)));
	const weight = delta => same[Math.min(256, Math.floor(delta * (64 / RELIEF_REACH) + 0.5))];
	const active = new Uint8Array(lw * lh);
	let span = 1;
	const interior = (at, x, y) => {
		const t = near[at];
		return t > 0 && (!x || Math.abs(near[at - 1] - t) < RELIEF_REACH) && (x + 1 === width || Math.abs(near[at + 1] - t) < RELIEF_REACH)
			&& (!y || Math.abs(near[at - width] - t) < RELIEF_REACH) && (y + 1 === height || Math.abs(near[at + width] - t) < RELIEF_REACH);
	};
	// A surface's relief at each sample: its nearness less the level around it, the level read only from samples of the
	// same surface (one pass across, one down). A sample on an edge is a mix of two surfaces (the pass is anti-aliased)
	// and stands for neither: it is left out. Samples are taken in pairs, one on each side, or not at all: a slope then
	// averages to its own centre, beside an edge and at the frame's border too, and has no relief.
	const levels = () => {
		for (let y = 0; y < lh; y += 1) {
			for (let x = 0; x < lw; x += 1) {
				const px = Math.min(width - 2, x * STEP + 2), py = Math.min(height - 2, y * STEP + 2), at = py * width + px;
				low[y * lw + x] = near[at];
				inside[y * lw + x] = interior(at, px, py);
			}
		}
		for (const [from, to, n, step, lines, lineStep] of [[low, across, lw, 1, lh, lw], [across, level, lh, lw, lw, 1]]) {
			for (let line = 0; line < lines; line += 1) {
				for (let i = 0; i < n; i += 1) {
					const at = line * lineStep + i * step, centre = low[at], reach = Math.min(radius, i, n - 1 - i);
					if (!inside[at]) continue;
					let acc = from[at], weights = 1;
					for (let k = 1; k <= reach; k += 1) {
						const a = at - k * step, b = at + k * step;
						if (!inside[a] || !inside[b]) continue;
						const diff = Math.max(Math.abs(low[a] - centre), Math.abs(low[b] - centre));
						const w = beside[k] * weight(diff);
						acc += w * (from[a] + from[b]);
						weights += 2 * w;
					}
					to[at] = acc / weights;
				}
			}
		}
		const gain = RELIEF * (255 - DEPTH_FLOOR) / span;
		for (let i = 0; i < level.length; i += 1) level[i] = inside[i] ? (low[i] - level[i]) * gain : 0;
		// The correction is a weighted average. If all four corners contribute
		// less than half a grey step, the base tone is accurate to one byte.
		for (let i = 0; i < level.length - lw - 1; i += 1) {
			active[i] = Math.max(Math.abs(level[i]), Math.abs(level[i + 1]), Math.abs(level[i + lw]), Math.abs(level[i + lw + 1])) >= 0.5;
		}
	};
	return {
		survey(half) {
			for (let i = 0; i < half.length; i += 64) { const t = table[half[i]]; if (t > 0) counts[Math.min(BINS - 1, Math.floor(t * BINS))] += 1; }
		},
		settle() {
			let total = 0, first = 0, last = BINS - 1;
			for (const n of counts) total += n;
			for (let seen = counts[first]; seen < total * CLIP && first < BINS - 1;) seen += counts[first += 1];
			for (let seen = counts[last]; seen < total * CLIP && last > 0;) seen += counts[last -= 1];
			const tone = new Float32Array(BINS + 1);
			const give = (last + 1 - first) * 0.05, from = Math.max(0, first - give), to = Math.min(BINS, last + 1 + give);
			span = (to - from) / BINS;
			// Weight the histogram toward the lens so a wide facade can't take
			// the small foreground subject's share of the contrast.
			const fitted = i => Math.min(1, Math.max(0, (i - from) / (to - from)));
			for (let i = 0; i < BINS; i += 1) tone[i + 1] = tone[i] + counts[i] * 2 ** (10 * fitted(i));
			const mass = tone[BINS];
			for (let i = 0; i <= BINS; i += 1) {
				tone[i] = !mass ? i / BINS : FULL_RANGE * (i / BINS)
					+ (1 - FULL_RANGE - TONE_BY_SURFACE) * fitted(i) + TONE_BY_SURFACE * (tone[i] / mass);
			}
			// Every positive half float through 1.0 (0x3c00) has one tone for the whole export.
			for (let bits = 1; bits < tones.length; bits += 1) {
				const bin = table[bits] * BINS, edge = Math.min(BINS - 1, Math.floor(bin));
				const curve = tone[edge] + (tone[edge + 1] - tone[edge]) * (bin - edge);
				tones[bits] = DEPTH_FLOOR + (255 - DEPTH_FLOOR) * curve;
			}
		},
		bytes(half) {
			for (let i = 0; i < count; i += 1) {
				const bits = half[i * 4];
				near[i] = table[bits];
				grey[i * 4] = tones[bits];
			}
			if (lw > 1 && lh > 1) {
				levels();
				for (let y = 0; y < height; y += 1) {
					const fy = Math.min(lh - 1, Math.max(0, (y - 2) / STEP)), y0 = Math.min(lh - 2, Math.floor(fy)), ty = fy - y0;
					for (let x = 0; x < width; x += 1) {
						const fx = Math.min(lw - 1, Math.max(0, (x - 2) / STEP)), x0 = Math.min(lw - 2, Math.floor(fx)), corner = y0 * lw + x0;
						if (!active[corner]) continue;
						const at = y * width + x, t = near[at], tx = fx - x0;
						if (!interior(at, x, y)) continue;
						const w00 = inside[corner] * (1 - tx) * (1 - ty) * weight(Math.abs(low[corner] - t));
						const w10 = inside[corner + 1] * tx * (1 - ty) * weight(Math.abs(low[corner + 1] - t));
						const w01 = inside[corner + lw] * (1 - tx) * ty * weight(Math.abs(low[corner + lw] - t));
						const w11 = inside[corner + lw + 1] * tx * ty * weight(Math.abs(low[corner + lw + 1] - t));
						const weights = w00 + w10 + w01 + w11;
						if (weights <= 1e-4) continue;
						const relief = (w00 * level[corner] + w10 * level[corner + 1] + w01 * level[corner + lw] + w11 * level[corner + lw + 1]) / weights;
						grey[at * 4] = Math.max(DEPTH_FLOOR, tones[half[at * 4]] + relief);
					}
				}
			}
			return new Uint8Array(soften(0, grey).buffer);
		},
	};
}

/** A shot's plate maker with its tone curve made: one pre-pass over the frames (about SURVEYED of them, evenly
 * spread, the last one always: where the surfaces of a shot stand does not need every frame). `draw(frame)` answers
 * that frame's PLATE_PASS read-back; `after(frame)` is the caller's own step between two frames. */
export async function surveyedDepthPlate(size, startFrame, endFrame, draw, after = null) {
	const plate = createDepthPlate(size.width, size.height), stride = Math.max(1, Math.ceil((endFrame - startFrame + 1) / SURVEYED));
	for (let frame = startFrame; frame <= endFrame; frame = frame < endFrame ? Math.min(endFrame, frame + stride) : frame + 1) {
		plate.survey(draw(frame));
		await after?.(frame);
	}
	plate.settle();
	return plate;
}

/** One frame's depth plate, made as the depth video makes its frames, from this frame's own surfaces. `size` is the
 * capture's { width, height }; `toDataUrl` encodes the RGBA bytes. */
export function depthStill(capture, camera, size, toDataUrl) {
	if (!capture.precise) {
		const first = renderPass(capture, capture.scene, camera, "depth", null, { depthCurve: "log" });
		if (!first) return null;
		const depthRange = depthRangeFromCounts(countDepthGreys(first), cameraDepthRange(camera), "log");
		const soften = createDepthSoftener(size.width, size.height, (DEPTH_SOFTEN_PX * size.height) / 1080);
		return renderPass(capture, capture.scene, camera, "depth", (buffer) => toDataUrl(soften(0, buffer)), { depthRange, depthCurve: "log" });
	}
	const half = renderPass(capture, capture.scene, camera, "depth", null, PLATE_PASS);
	if (!half) return null;
	const plate = createDepthPlate(size.width, size.height);
	plate.survey(half);
	plate.settle();
	return toDataUrl(plate.bytes(half));
}
