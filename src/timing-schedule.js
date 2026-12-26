/**
 * Precompute a fixed-frame timing schedule for a rail ride.
 *
 * Rail playback samples one normalized time per timeline frame. Building this
 * immutable table once avoids rebuilding cut bounds and integrating an
 * envelope for every frame (and again for the previous frame's speed).
 */
const clamp = (value, min, max) => Math.min(max, Math.max(min, value));
const finite = (value, fallback = 0) => (typeof value === "number" && Number.isFinite(value) ? value : fallback);

export function createTimingSchedule(timing, frameCount) {
	const count = Math.max(0, Math.floor(finite(frameCount, 0)));
	const progress = new Array(count);
	if (count === 0) return Object.freeze({ frameCount: 0, progress: Object.freeze(progress) });
	if (count === 1) {
		progress[0] = 0;
		return Object.freeze({ frameCount: 1, progress: Object.freeze(progress) });
	}
	if (!timing) {
		for (let frame = 0; frame < count; frame += 1) progress[frame] = frame / (count - 1);
		return Object.freeze({ frameCount: count, progress: Object.freeze(progress) });
	}

	const cuts = Array.isArray(timing.cuts) ? timing.cuts : [];
	const bounds = [{ t: 0, d: 0 }, ...cuts, { t: 1, d: 1 }];
	const prefixes = (Array.isArray(timing.envelopes) ? timing.envelopes : []).map((envelope) => {
		const prefix = new Array(envelope.length);
		prefix[0] = 0;
		for (let index = 1; index < envelope.length; index += 1) {
			prefix[index] = prefix[index - 1] + (envelope[index - 1] + envelope[index]) / 2;
		}
		return { envelope, prefix, total: prefix.at(-1) ?? 0 };
	});
	const samplePrefix = (compiled, x) => {
		if (!compiled || compiled.envelope.length < 2 || compiled.total <= 1e-9) return clamp(x, 0, 1);
		const position = clamp(x, 0, 1) * (compiled.envelope.length - 1);
		const index = Math.min(compiled.envelope.length - 2, Math.floor(position));
		const fraction = position - index;
		const edge = compiled.envelope[index] * (1 - fraction) + compiled.envelope[index + 1] * fraction;
		const area = compiled.prefix[index] + ((compiled.envelope[index] + edge) / 2) * fraction;
		return area / compiled.total;
	};

	let segment = 0;
	for (let frame = 0; frame < count; frame += 1) {
		const u = frame / (count - 1);
		while (segment < cuts.length && u > cuts[segment].t) segment += 1;
		const a = bounds[segment];
		const b = bounds[segment + 1];
		const span = b.t - a.t;
		const local = span > 1e-9 ? (u - a.t) / span : 1;
		progress[frame] = a.d + (b.d - a.d) * samplePrefix(prefixes[segment], local);
	}
	return Object.freeze({ frameCount: count, progress: Object.freeze(progress) });
}
