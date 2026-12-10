// Keep a body in a moving camera's picture. A follow or rail camera is derived from one point of its subject
// (cc-view camera_follow.rs: the hips' path, aimed at a fixed chest height), so a pose that reaches below or above that
// point (a long stride, a crouch, a seat on the floor, an arm up) can leave the frame. holdBody looks at the body
// as it is posed at each frame (its joints) and changes the camera only as far as the joints need: first the aim
// (pan and tilt), then, where the body is too big for the lens at that distance and the camera may move, a dolly
// back from the body. Corrections are eased over neighbouring frames so the camera does not jerk, and a last pass
// makes sure every frame that can hold its joints does. Joints too wide for the picture are centred in it. The aim
// is found by a search that turns by the joints' box, step by step; where that search does not come to rest (a
// joint behind the lens, or joints that span about a quarter turn or more from where the camera stands: each step
// then swings past the middle by more than it corrects) there is no such aim and the frame asks for no correction.
// A frame that does not hold its joints then takes the mean of the turns around it, so a centred aim follows the
// box's middle without its frame-by-frame steps and comes and goes eased (#1455).
// Pure: { pos, yaw, pitch } samples (cc-view camera_follow.rs conventions) in, the same shape out; a frame without joints
// is left as it is.

/** Share of the half frame the joints may reach: a little room at the edges. */
const HOLD_MARGIN = 0.92;
const STEP = 0.04, MAX_STEPS = 80, AIM_ITERATIONS = 12, REST_ITERATIONS = 60, NEAR = 0.05;
/** How far a tilt this module asks for may go: short of straight up or down. */
const PITCH_LIMIT = 1.5;

const wrapAngle = (a) => Math.atan2(Math.sin(a), Math.cos(a));

/** Where joints land in the picture of { pos, yaw, pitch }: their NDC box, or null when one is behind the lens. */
export function screenBox(sample, points, { tanV, aspect }) {
	const cy = Math.cos(sample.yaw), sy = Math.sin(sample.yaw), cp = Math.cos(sample.pitch), sp = Math.sin(sample.pitch);
	const f = [-sy * cp, sp, -cy * cp], r = [cy, 0, -sy], u = [r[1] * f[2] - r[2] * f[1], r[2] * f[0] - r[0] * f[2], r[0] * f[1] - r[1] * f[0]];
	const box = { xMin: Infinity, xMax: -Infinity, yMin: Infinity, yMax: -Infinity };
	for (const [x, y, z] of points) {
		const d = [x - sample.pos.x, y - sample.pos.y, z - sample.pos.z], depth = d[0] * f[0] + d[1] * f[1] + d[2] * f[2];
		if (depth <= NEAR) return null;
		const sx = (d[0] * r[0] + d[1] * r[1] + d[2] * r[2]) / (depth * tanV * aspect), syy = (d[0] * u[0] + d[1] * u[1] + d[2] * u[2]) / (depth * tanV);
		box.xMin = Math.min(box.xMin, sx); box.xMax = Math.max(box.xMax, sx); box.yMin = Math.min(box.yMin, syy); box.yMax = Math.max(box.yMax, syy);
	}
	return box;
}

const holds = (box, margin) => !!box && box.xMin >= -margin && box.xMax <= margin && box.yMin >= -margin && box.yMax <= margin;

/** The NDC shift that brings [lo, hi] inside [-m, m]: none when it is inside, else the least move (centred when too wide). */
function shiftInto(lo, hi, m) {
	if (hi - lo > 2 * m) return (lo + hi) / 2;
	return hi > m ? hi - m : lo < -m ? lo + m : 0;
}

/** Pan and tilt only as far as the joints need: where the search stands after `steps` turns, or sooner where it rests. */
function reaim(sample, points, lens, margin, steps = AIM_ITERATIONS) {
	let out = sample;
	for (let i = 0; i < steps; i += 1) {
		const box = screenBox(out, points, lens);
		if (!box) return out;
		const dx = shiftInto(box.xMin, box.xMax, margin), dy = shiftInto(box.yMin, box.yMax, margin);
		if (Math.abs(dx) < 1e-4 && Math.abs(dy) < 1e-4) return out;
		out = { ...out, yaw: out.yaw - Math.atan(dx * lens.tanV * lens.aspect), pitch: Math.max(-PITCH_LIMIT, Math.min(PITCH_LIMIT, out.pitch + Math.atan(dy * lens.tanV))) };
	}
	return out;
}

/** The aim the search rests at when it is carried on from `sample` (the joints held, or centred where they are too wide), or null where it does not come to rest. */
function settled(sample, points, lens, margin) {
	const out = reaim(sample, points, lens, margin, REST_ITERATIONS), box = screenBox(out, points, lens);
	return box && Math.abs(shiftInto(box.xMin, box.xMax, margin)) < 1e-4 && Math.abs(shiftInto(box.yMin, box.yMax, margin)) < 1e-4 ? out : null;
}

const middle = (points) => {
	const sum = points.reduce((acc, p) => [acc[0] + p[0], acc[1] + p[2]], [0, 0]);
	return { x: sum[0] / points.length, z: sum[1] / points.length };
};

/** Back along the floor from the body's middle by `extra` metres (a camera standing on it is pushed aside along x). */
function dollied(sample, centre, extra) {
	if (!(extra > 0)) return sample;
	const dx = sample.pos.x - centre.x, dz = sample.pos.z - centre.z, len = Math.hypot(dx, dz);
	const ux = len > 1e-6 ? dx / len : 1, uz = len > 1e-6 ? dz / len : 0;
	return { ...sample, pos: { ...sample.pos, x: sample.pos.x + ux * extra, z: sample.pos.z + uz * extra } };
}

/** One frame: the aim that holds the joints and, when the camera may move, the dolly back it needs ({ sample, extra }). */
function fitFrame(sample, points, lens, { dolly, margin }) {
	const centre = middle(points), start = Math.hypot(sample.pos.x - centre.x, sample.pos.z - centre.z);
	let extra = 0, fitted = reaim(sample, points, lens, margin);
	for (let k = 0; dolly && k < MAX_STEPS && !holds(screenBox(fitted, points, lens), margin); k += 1) {
		extra += STEP * Math.max(start + extra, 0.5);
		fitted = reaim(dollied(sample, centre, extra), points, lens, margin);
	}
	return { sample: fitted, extra };
}

/** max over ±w then the mean over ±w: smooth, and never below the input at any frame. */
function easeUp(values, w) {
	const n = values.length, at = (a, i) => a[Math.max(0, Math.min(n - 1, i))];
	const peak = values.map((_, i) => { let m = 0; for (let k = -w; k <= w; k += 1) m = Math.max(m, at(values, i + k)); return m; });
	return peak.map((_, i) => { let s = 0; for (let k = -w; k <= w; k += 1) s += at(peak, i + k); return s / (2 * w + 1); });
}
const easeSigned = (values, w) => {
	const up = easeUp(values.map((v) => Math.max(v, 0)), w), down = easeUp(values.map((v) => Math.max(-v, 0)), w);
	return up.map((v, i) => v - down[i]);
};
/** The mean of the values within h frames of frame f (the ends repeat). */
const meanAround = (values, f, h) => {
	let sum = 0;
	for (let k = -h; k <= h; k += 1) sum += values[Math.max(0, Math.min(values.length - 1, f + k))];
	return sum / (2 * h + 1);
};

/**
 * track: camera samples, one per frame; bodies: the subject's joints at each of those frames ([[x, y, z], ...] or
 * null); fovDeg: the vertical field of view a sample without its own fovDeg renders with; aspect: the picture's
 * width / height; dolly: false keeps every camera where it is (a rail) and only re-aims; fps sets how long a
 * correction is eased in and out. Samples that roll the picture keep their framing (rolled framing is the user's).
 */
export function holdBody(track, bodies, { fovDeg, aspect, dolly = true, fps = 24, margin = HOLD_MARGIN, easeSeconds = 0.4 } = {}) {
	if (!Array.isArray(track) || !Array.isArray(bodies) || !(aspect > 0)) return track;
	const lensOf = (sample) => ({ tanV: Math.tan(((Number.isFinite(sample.fovDeg) ? sample.fovDeg : fovDeg) * Math.PI) / 360), aspect });
	const usable = (f) => track[f] && !track[f].rollDeg && Array.isArray(bodies[f]) && bodies[f].length > 0 && Number.isFinite(lensOf(track[f]).tanV);
	if (!track.some((_, f) => usable(f))) return track;
	const w = Math.max(1, Math.round(easeSeconds * fps));
	// 1. how far each frame must dolly back (with its best aim), eased so the camera glides out and back in
	const extras = easeUp(track.map((sample, f) => (dolly && usable(f) ? fitFrame(sample, bodies[f], lensOf(sample), { dolly, margin }).extra : 0)), w);
	const moved = track.map((sample, f) => (usable(f) ? dollied(sample, middle(bodies[f]), extras[f]) : sample));
	// 2. the pan and tilt each frame needs from there, eased the same way; a frame whose search does not rest asks for none
	const held = (sample, f) => holds(screenBox(sample, bodies[f], lensOf(sample)), margin);
	const aims = moved.map((sample, f) => (usable(f) && settled(sample, bodies[f], lensOf(sample), margin)) || sample);
	const tilts = easeSigned(aims.map((aim, f) => aim.pitch - moved[f].pitch), w), pans = easeSigned(aims.map((aim, f) => wrapAngle(aim.yaw - moved[f].yaw)), w);
	// 3. every frame that can hold its joints does, whatever the easing did; one that cannot centres them where that aim exists
	const out = moved.map((sample, f) => {
		if (!usable(f)) return sample;
		const eased = { ...sample, yaw: sample.yaw + pans[f], pitch: sample.pitch + tilts[f] };
		if (held(eased, f)) return eased;
		const fitted = fitFrame(eased, bodies[f], lensOf(sample), { dolly, margin }).sample;
		return held(fitted, f) ? fitted : settled(fitted, bodies[f], lensOf(sample), margin) ?? eased;
	});
	// 4. a frame that still does not hold its joints takes the mean of the turns around it: over the easing width, and
	// over fewer frames the nearer a frame that holds is, so it joins that frame's aim. The tilt goes no further past
	// the limit than the camera's own aim is.
	const loose = out.map((sample, f) => usable(f) && !held(sample, f));
	if (!loose.some(Boolean)) return out;
	const reach = new Array(out.length).fill(w);
	for (let f = 0, d = w; f < out.length; f += 1) { d = loose[f] ? d + 1 : 0; reach[f] = Math.min(reach[f], d); }
	for (let f = out.length - 1, d = w; f >= 0; f -= 1) { d = loose[f] ? d + 1 : 0; reach[f] = Math.min(reach[f], d); }
	const turned = { pan: out.map((sample, f) => wrapAngle(sample.yaw - moved[f].yaw)), tilt: out.map((sample, f) => sample.pitch - moved[f].pitch) };
	return out.map((sample, f) => {
		if (!loose[f]) return sample;
		const own = moved[f].pitch, pitch = own + meanAround(turned.tilt, f, reach[f]);
		return { ...sample, yaw: moved[f].yaw + meanAround(turned.pan, f, reach[f]), pitch: Math.max(Math.min(-PITCH_LIMIT, own), Math.min(Math.max(PITCH_LIMIT, own), pitch)) };
	});
}
