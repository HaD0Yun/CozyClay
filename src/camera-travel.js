// A camera that travels with its subjects through a shot (frame_shot over: "travel"). Pure over the subjects' posed joints
// per frame (a compile's out, as motion3/shot-framing.js reads it): the rail is the subjects' own path set off by the asked
// framing (size gives the distance for the lens, view and side where the camera stands against the direction of travel,
// level the lens height), simplified to the points that carry its shape, with a dolly timing that keeps the camera beside
// the subjects where their speed changes. travelChecks measures what a camera track shows of the joints, frame by frame.
// One length sets what the rail follows: the camera's distance. The direction of travel is read over that much path either
// side (so a body at rest, a step's sway and a bend tighter than the camera is far do not turn the camera), and the rail
// keeps within a share of it of where each frame's camera would stand.
import { blockersAt, HIDDEN_SHARE } from "./motion3/sightline.js";
import { buildRail } from "./camera-follow.js";
import { buildShotCameraTracks } from "./camera-direction.js";
import { CUT_MIN_GAP, ENVELOPE_POINTS, createTiming } from "./speed-envelope.js";

const DEG = Math.PI / 180, MARGIN = 1.1, PAD = 0.12, CLEAR = 0.25;
// TOLERANCE: the share of the camera's distance the rail may stand off its planned place (the subjects' size changes by no
// more). MAX_POINTS, MAX_MARKS, MAX_CUTS: what a rail, its crane and its dolly timing take (shot.setCameraRail, speed-envelope.js).
const TOLERANCE = 0.05, MAX_POINTS = 512, MAX_MARKS = 8, MAX_CUTS = 7;
const jointsAt = (out, f) => out.frames?.[f - (out.f0 ?? 0)]?.s.P ?? [];
const clamp = (v, lo, hi) => Math.max(lo, Math.min(hi, v));
/** The mean over `w` frames either side, over fewer toward the ends, so the first and the last value stay. */
const smooth = (v, w) => v.map((_, i) => { const h = Math.min(w, i, v.length - 1 - i); let s = 0; for (let k = i - h; k <= i + h; k++) s += v[k]; return s / (2 * h + 1); });

/** The subjects' middle on the floor, their lowest point and height at each frame (null where no joint is posed). */
function pathOf(out, frames) {
	return frames.map(f => {
		const P = jointsAt(out, f);
		if (!P.length) return null;
		const xs = P.map(p => p[0]), ys = P.map(p => p[1]), zs = P.map(p => p[2]), mid = v => (Math.min(...v) + Math.max(...v)) / 2;
		return { f, x: mid(xs), z: mid(zs), low: Math.min(...ys), height: Math.max(...ys) - Math.min(...ys), P };
	});
}

/** How far the subjects' middle goes over the frames (the diagonal of the ground it covers) and its mean place: { extentM, middle: [x, y, z] }; null without poses. */
export function travelSpan(out, frames) {
	const rows = pathOf(out, frames).filter(Boolean), xs = rows.map(r => r.x), zs = rows.map(r => r.z), mean = v => v.reduce((a, b) => a + b, 0) / v.length;
	return rows.length ? { extentM: Math.hypot(Math.max(...xs) - Math.min(...xs), Math.max(...zs) - Math.min(...zs)), middle: [mean(xs), mean(rows.map(r => r.low + r.height / 2)), mean(zs)] } : null;
}

/** The indices of the points { x, z } that carry a line's shape: every point stays within `tolerance` of the kept line
 * (measured to its segments, so a line that doubles back keeps its turn); the tolerance grows until at most `most` are kept. */
function shapeOf(points, tolerance, most) {
	const off = (p, a, b) => { const ux = b.x - a.x, uz = b.z - a.z, L = ux * ux + uz * uz, t = L > 0 ? clamp(((p.x - a.x) * ux + (p.z - a.z) * uz) / L, 0, 1) : 0; return Math.hypot(p.x - a.x - t * ux, p.z - a.z - t * uz); };
	for (let eps = tolerance; ; eps *= 1.5) {
		const kept = new Set([0, points.length - 1]), stack = [[0, points.length - 1]];
		while (stack.length) {
			const [a, b] = stack.pop();
			let worst = eps, at = -1;
			for (let i = a + 1; i < b; i++) { const d = off(points[i], points[a], points[b]); if (d > worst) { worst = d; at = i; } }
			if (at > 0) { kept.add(at); stack.push([a, at], [at, b]); }
		}
		if (kept.size <= most) return [...kept].sort((p, q) => p - q);
	}
}

/** A path as it is walked: over(values, reach) answers, for each frame, the mean of the values of the frames within `reach`
 * metres of walking either side, each weighed by the path it walks; spread(values) the largest of each value less the metres
 * walked to its frame (a value reaches its neighbours a metre less per metre walked); headings(reach) the direction of travel
 * (degrees of azimuth, 0 toward +z) read over `reach` metres of the path either side and eased over that much again. All
 * follow the path walked, not time: a body at rest keeps what the stretch it stands on has, and a path that doubles back
 * turns the direction over `reach` of walking. */
function walked(path) {
	const n = path.length, cum = [0];
	for (let i = 1; i < n; i++) cum.push(cum[i - 1] + Math.hypot(path[i].x - path[i - 1].x, path[i].z - path[i - 1].z));
	const total = cum[n - 1], first = s => { let lo = 0, hi = n - 1; while (hi - lo > 1) { const m = (lo + hi) >> 1; if (cum[m] <= s) lo = m; else hi = m; } return lo; };
	const at = s => { const lo = first(s), hi = Math.min(n - 1, lo + 1), span = cum[hi] - cum[lo], t = span > 0 ? clamp((s - cum[lo]) / span, 0, 1) : 0; return { x: path[lo].x + (path[hi].x - path[lo].x) * t, z: path[lo].z + (path[hi].z - path[lo].z) * t }; };
	const weight = cum.map((_, i) => (cum[Math.min(n - 1, i + 1)] - cum[Math.max(0, i - 1)]) / 2);
	const within = (s, reach) => [first(Math.max(0, s - reach)), Math.min(n - 1, first(Math.min(total, s + reach)) + 1)];
	const over = (values, reach) => cum.map((s, i) => {
		let sum = 0, all = 0;
		for (let [k, end] = within(s, reach); k <= end; k++) { sum += values[k] * weight[k]; all += weight[k]; }
		return all > 1e-9 ? sum / all : values[i];
	});
	const spread = values => { const most = Math.max(...values); return cum.map((s, i) => { let v = values[i]; for (let [k, end] = within(s, most); k <= end; k++) v = Math.max(v, values[k] - Math.abs(cum[k] - s)); return v; }); };
	const headings = reach => {
		const raw = cum.map(s => { const a = at(Math.max(0, s - reach)), b = at(Math.min(total, s + reach)), dx = b.x - a.x, dz = b.z - a.z; return Math.hypot(dx, dz) > 1e-6 ? Math.atan2(dx, dz) / DEG : null; });
		const known = raw.map((h, i) => [h, i]).filter(([h]) => h !== null);
		if (!known.length) return null;
		const filled = raw.map((h, i) => h ?? known.reduce((best, k) => (Math.abs(k[1] - i) < Math.abs(best[1] - i) ? k : best))[0]);
		for (let i = 1; i < n; i++) filled[i] = filled[i - 1] + ((((filled[i] - filled[i - 1] + 180) % 360) + 360) % 360) - 180;
		return over(over(filled, reach / 2), reach / 2);
	};
	return { spread, headings };
}

/**
 * The rail for a travelling camera over frames (absolute frame numbers, one per frame of the ridden span).
 * opts: { tanV, aspect, fraction (of the picture's height the subjects fill), levelShare, turnDeg (the view off the direction
 * of travel, signed by side), fps, solids, limit (largest |x|, |z| of a camera point), maxHeight, aimAt(frame): the point
 * { x, y, z } the camera aims at (the rail's cast aim; default the subjects' middle), so the picture holds them about it }.
 * Answers { travels: false, extentM, holdsM } when the subjects' middle stays inside half the width a held frame of that
 * size holds, else { travels: true, points, height (a number or crane marks), dollyTiming, distanceM, extentM, holdsM,
 * nearerM (the most a wall brought the camera in), nearerFrames [first, last], clamped (a point was kept inside the world's
 * bounds) }; null without poses.
 */
export function planTravel(out, frames, opts) {
	const rows = pathOf(out, frames), n = rows.length;
	if (!n || rows.some(row => !row)) return null;
	const H = Math.max(...rows.map(row => row.height), 0.1), { extentM } = travelSpan(out, frames), holdsM = (H / opts.fraction) * opts.aspect * 0.5;
	if (extentM <= holdsM) return { travels: false, extentM, holdsM };
	// what the camera travels with: where it aims, without the sway of a step (half a second either side)
	const w = Math.max(2, Math.round((opts.fps ?? 24) / 2)), aims = rows.map(row => opts.aimAt?.(row.f) ?? { x: row.x, y: row.low + row.height / 2, z: row.z });
	const cx = smooth(aims.map(a => a.x), w), cz = smooth(aims.map(a => a.z), w), low = smooth(rows.map(row => row.low), w), path = walked(cx.map((x, i) => ({ x, z: cz[i] })));
	// one distance for the whole shot: the farthest any frame needs to hold the subjects at the asked size and inside the
	// picture; the direction of travel is read over that distance, first over the distance the size alone asks
	let az = null, distanceM = H / (2 * opts.fraction * opts.tanV);
	for (let pass = 0; pass < 2; pass++) {
		const travel = path.headings(distanceM);
		if (!travel) return null;
		az = travel.map(h => h + opts.turnDeg);
		distanceM = Math.max(...rows.map((row, i) => {
			const back = [Math.sin(az[i] * DEG), Math.cos(az[i] * DEG)], right = [back[1], -back[0]], aim = aims[i];
			return Math.max(H / (2 * opts.fraction * opts.tanV), ...row.P.map(p => (p[0] - aim.x) * back[0] + (p[2] - aim.z) * back[1]
				+ MARGIN * Math.max((Math.abs((p[0] - aim.x) * right[0] + (p[2] - aim.z) * right[1]) + PAD) / (opts.aspect * opts.tanV), (Math.abs(p[1] - aim.y) + PAD) / opts.tanV)));
		}));
	}
	const eyeAt = (i, d) => [cx[i] + Math.sin(az[i] * DEG) * d, clamp(low[i] + H * opts.levelShare, 0.1, opts.maxHeight ?? 240), cz[i] + Math.cos(az[i] * DEG) * d];
	// a wall where the camera would stand: the camera comes in toward the subjects as far as shows them (not at all where
	// nothing does), a metre nearer per metre they walk at the most, and the answer says how far
	const blocked = new Array(n).fill(0), step = Math.max(1, Math.round(n / 48));
	for (let i = 0; i < n; i += step) {
		const shows = d => blockersAt(out, eyeAt(i, d), rows[i].f, [], opts.solids ?? {}).share < CLEAR;
		if (shows(distanceM)) continue;
		const k = [0.85, 0.7, 0.55, 0.4, 0.3].find(scale => shows(distanceM * scale));
		if (k) for (let j = Math.max(0, i - step + 1); j < Math.min(n, i + step); j++) blocked[j] = Math.max(blocked[j], distanceM * (1 - k));
	}
	const near = path.spread(blocked);
	const limit = (opts.limit ?? Infinity) - 0.1;
	let clamped = false;
	const eyes = rows.map((_, i) => { const e = eyeAt(i, distanceM - near[i]), x = clamp(e[0], -limit, limit), z = clamp(e[2], -limit, limit); clamped ||= x !== e[0] || z !== e[2]; return { x, y: e[1], z }; });
	const kept = shapeOf(eyes, TOLERANCE * distanceM, MAX_POINTS), points = kept.map(i => ({ x: +eyes[i].x.toFixed(3), z: +eyes[i].z.toFixed(3) })), rail = buildRail(points);
	if (!rail) return null;
	// where on the rail each frame's camera stands: the rail's nearest place between the two kept points around it (on its
	// line between samples, not at a sample), never going back
	const mark = [0];
	for (let k = 1, j = 0; k < points.length; k++) { while (j < rail.points.length - 1 && Math.hypot(rail.points[j].x - points[k].x, rail.points[j].z - points[k].z) > 1e-6) j++; mark.push(j); }
	const along = [];
	for (let k = 0; k < kept.length - 1; k++) for (let i = k ? kept[k] + 1 : 0; i <= kept[k + 1]; i++) {
		let best = Infinity, place = rail.cumLen[mark[k]];
		for (let j = mark[k]; j < mark[k + 1]; j++) {
			const a = rail.points[j], b = rail.points[j + 1], ux = b.x - a.x, uz = b.z - a.z, L = ux * ux + uz * uz, t = L > 0 ? clamp(((eyes[i].x - a.x) * ux + (eyes[i].z - a.z) * uz) / L, 0, 1) : 0, off = Math.hypot(eyes[i].x - a.x - t * ux, eyes[i].z - a.z - t * uz);
			if (off < best) { best = off; place = rail.cumLen[j] + t * (rail.cumLen[j + 1] - rail.cumLen[j]); }
		}
		along.push(Math.max(along.at(-1) ?? 0, place));
	}
	const d = along.map(s => s / rail.length), at = u => { const x = clamp(u, 0, 1) * (n - 1), lo = Math.floor(x), hi = Math.min(n - 1, lo + 1); return d[lo] + (d[hi] - d[lo]) * (x - lo); };
	// time-distance pins, as many as give each speed sample a frame, with the travel's speed between them
	const cuts = [], segments = clamp(Math.round((n - 1) / ENVELOPE_POINTS), 1, MAX_CUTS + 1);
	for (let k = 1; k < segments; k++) {
		const i = Math.round((k * (n - 1)) / segments), t = i / (n - 1), last = cuts.at(-1) ?? { t: 0, d: 0 };
		if (d[i] > last.d + 0.01 && d[i] < 0.99 && t > last.t + CUT_MIN_GAP && t < 1 - CUT_MIN_GAP) cuts.push({ t, d: d[i] });
	}
	const bounds = [{ t: 0 }, ...cuts, { t: 1 }];
	const envelopes = bounds.slice(1).map((b, k) => Array.from({ length: ENVELOPE_POINTS }, (_, j) => {
		const spacing = (b.t - bounds[k].t) / (ENVELOPE_POINTS - 1), u = bounds[k].t + spacing * j, h = Math.max(0.5 / Math.max(1, n - 1), spacing / 2);
		const from = Math.max(0, u - h), to = Math.min(1, u + h);
		return Math.max(0, (at(to) - at(from)) / (to - from));
	}));
	// the lens height along the rail: one number, or the crane marks that carry its changes
	const ys = eyes.map(e => e.y), flat = Math.max(...ys) - Math.min(...ys) < TOLERANCE * distanceM;
	const crane = flat ? [] : shapeOf(eyes.map((e, i) => ({ x: d[i] * rail.length, z: e.y })), TOLERANCE * distanceM, MAX_MARKS)
		.map(i => ({ t: clamp(d[i], 0, 1), height: ys[i] })).filter((m, k, all) => k === 0 || m.t > all[k - 1].t + 1e-3);
	const nearIdx = near.map((v, i) => (v > 0.05 ? i : -1)).filter(i => i >= 0), nearerM = Math.max(0, ...near);
	return { travels: true, points, height: crane.length < 2 ? ys[0] : crane,
		dollyTiming: createTiming({ cuts, envelopes }), distanceM, extentM, holdsM, nearerM, nearerFrames: nearIdx.length ? [rows[nearIdx[0]].f, rows[nearIdx.at(-1)].f] : null, clamped };
}

/** The camera the Studio plays at each frame of the shot (camera-direction.js, as playback and export build it): [{ frame, pos, yaw, pitch, fovDeg }]. */
export function travelTrack({ shot, frameCount, fps, aimAt, filmback, fovDeg }) {
	const subjectTrack = Array.from({ length: frameCount }, (_, f) => aimAt(shot.subjectIds?.[0], f) ?? { x: 0, z: 0 });
	const combined = buildShotCameraTracks({ shots: [shot], subjectTrack, fps, aimAt, filmback, fovDeg });
	const rows = [];
	for (let f = shot.startFrame; f <= shot.endFrame; f++) if (combined[f]) rows.push({ frame: f, fovDeg, ...combined[f] });
	return rows;
}

/**
 * What a camera track shows of the subjects' joints: { frames (measured), inPicture (frames with every joint in the picture),
 * clipped / behindCamera / hidden: first frames where it happens (at most 6), hiddenFrames of sampled (hidden is looked for
 * on up to 24 frames), screenFraction [min, max] of the picture's height the joints span, middle (its median) and derivedSize
 * at the middle }.
 */
export function travelChecks(out, cams, { aspect, solids }) {
	const clipped = [], behind = [], hidden = [], fractions = [], every = Math.max(1, Math.round(cams.length / 24));
	let sampled = 0;
	cams.forEach((cam, k) => {
		const P = jointsAt(out, cam.frame);
		if (!P.length) return;
		const tanV = Math.tan(((cam.fovDeg ?? 45) * DEG) / 2), cp = Math.cos(cam.pitch), ahead = [-Math.sin(cam.yaw) * cp, Math.sin(cam.pitch), -Math.cos(cam.yaw) * cp];
		const right = [Math.cos(cam.yaw), 0, -Math.sin(cam.yaw)], up = [right[1] * ahead[2] - right[2] * ahead[1], right[2] * ahead[0] - right[0] * ahead[2], right[0] * ahead[1] - right[1] * ahead[0]];
		const eye = [cam.pos.x, cam.pos.y, cam.pos.z], dot = (a, b) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
		const screen = P.map(p => { const rel = [p[0] - eye[0], p[1] - eye[1], p[2] - eye[2]], depth = dot(rel, ahead); return { depth, x: dot(rel, right) / (Math.max(depth, 1e-6) * tanV * aspect), y: dot(rel, up) / (Math.max(depth, 1e-6) * tanV) }; });
		if (screen.some(s => s.depth <= 0)) behind.push(cam.frame);
		if (screen.some(s => s.depth <= 0 || Math.abs(s.x) > 1 || Math.abs(s.y) > 1)) clipped.push(cam.frame);
		fractions.push((Math.max(...screen.map(s => s.y)) - Math.min(...screen.map(s => s.y))) / 2);
		if (k % every) return;
		sampled++;
		if (blockersAt(out, eye, cam.frame, [], solids ?? {}).share >= HIDDEN_SHARE) hidden.push(cam.frame);
	});
	const sorted = [...fractions].sort((a, b) => a - b), middle = sorted[Math.floor(sorted.length / 2)] ?? 0;
	const derivedSize = [['extreme close-up', 2.8], ['close-up', 1.6], ['medium close-up', 1.15], ['medium shot', 0.8], ['medium-wide shot', 0.52], ['wide shot', 0.3], ['extreme wide shot', 0]].find(([, x]) => middle >= x)[0];
	return { frames: fractions.length, inPicture: fractions.length - clipped.length, clipped: clipped.slice(0, 6), behindCamera: behind.slice(0, 6), hidden: hidden.slice(0, 6), hiddenFrames: hidden.length, sampled,
		screenFraction: sorted.length ? [+sorted[0].toFixed(2), +sorted.at(-1).toFixed(2)] : [0, 0], middle: +middle.toFixed(3), derivedSize };
}
