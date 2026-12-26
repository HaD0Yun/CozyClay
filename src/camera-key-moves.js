// What a run of camera keys does, segment by segment, for the move slate and
// the prompts (#1518). Neighbouring keys alone say little when the keys are
// dense: a key per frame moves the lens a few centimetres, under every still
// threshold, so a dolly read pair by pair is "static" 47 times. A key that the
// move through its neighbours already passes (within those thresholds, in the
// subject-centred coordinates interpolateFraming eases in) adds no move of its
// own and drops out; each remaining segment is classified against the subject
// where it stands at both of its keys, the way cameraMoveAt rides it (#1392),
// so a camera following a walking subject is not an orbit round where it set off.
import { STILL_ANGLE_DEG, STILL_POS_M, ZOOM_MM, classifyMove, decompose, shortestArc } from "./camera-move.js";
import { usedSensorHeightMm } from "./shot.js";

const ORIGIN = { x: 0, z: 0, rot: 0 };
const STILL_ANGLE = (STILL_ANGLE_DEG * Math.PI) / 180;

/** Each key as distance, azimuth and height round its subject, and the lens's yaw, pitch and 24 mm-gate focal length;
 * azimuth and yaw unwrapped, so a turn through ±180° stays one straight run. */
function moveCoords(keys, subjects, filmback) {
	const gate = 24 / usedSensorHeightMm(filmback.sensorId, filmback.aspectRatio);
	const coords = [];
	for (const [i, { framing }] of keys.entries()) {
		const { r, azimuth, height, focalMm } = decompose(framing, subjects[i], filmback), prev = coords[i - 1];
		coords.push({
			r, h: height, pitch: framing.pitch, focal: focalMm * gate,
			az: prev ? prev.az + shortestArc(prev.az, azimuth) : azimuth,
			yaw: prev ? prev.yaw + shortestArc(prev.yaw, framing.yaw) : framing.yaw,
		});
	}
	return coords;
}

/** How far key p strays from the straight move a -> b, in still thresholds: over 1, p turns the move. */
function strayFrom(a, p, b) {
	const arc = Math.max((a.r + b.r) / 2, 1e-6); // metres per radian of azimuth
	const axes = (q) => [q.r / STILL_POS_M, (q.az * arc) / STILL_POS_M, q.h / STILL_POS_M, q.yaw / STILL_ANGLE, q.pitch / STILL_ANGLE, q.focal / ZOOM_MM];
	const A = axes(a), P = axes(p), d = axes(b).map((value, i) => value - A[i]);
	const length2 = d.reduce((sum, value) => sum + value * value, 0);
	const t = length2 > 0 ? Math.min(1, Math.max(0, P.reduce((sum, value, i) => sum + (value - A[i]) * d[i], 0) / length2)) : 0;
	const off = P.map((value, i) => value - A[i] - d[i] * t);
	return Math.max(Math.hypot(off[0], off[1], off[2]), Math.abs(off[3]), Math.abs(off[4]), Math.abs(off[5]));
}

/** The keys between s and e the move turns at (Douglas-Peucker), in order. */
function turningKeys(coords, s, e, out) {
	let worst = 1, at = -1;
	for (let k = s + 1; k < e; k += 1) {
		const stray = strayFrom(coords[s], coords[k], coords[e]);
		if (stray > worst) { worst = stray; at = k; }
	}
	// classifyMove measures azimuth and yaw the short way round, so a span turning half a circle or more splits too
	if (at < 0 && e - s > 1 && Math.max(Math.abs(coords[e].az - coords[s].az), Math.abs(coords[e].yaw - coords[s].yaw)) >= Math.PI) at = (s + e) >> 1;
	if (at < 0) return out;
	turningKeys(coords, s, at, out);
	out.push(at);
	return turningKeys(coords, at, e, out);
}

/**
 * Classify a keyed camera move: keys sorted by frame ({ frame, framing }),
 * subjectAt(frame) the subject's ground point there (null: the origin).
 * @returns one classifyMove result per segment between the keys the move turns at
 */
export function classifyMoveSequence(keys, subjectAt, { fps, ...opts }) {
	if (keys.length < 2) return [];
	const subjects = keys.map((key) => subjectAt(key.frame) ?? ORIGIN);
	const ends = [0, ...turningKeys(moveCoords(keys, subjects, opts), 0, keys.length - 1, []), keys.length - 1];
	return ends.slice(1).map((e, i) => {
		const s = ends[i];
		return classifyMove(keys[s].framing, keys[e].framing, { from: subjects[s], to: subjects[e] }, { durationS: (keys[e].frame - keys[s].frame) / fps, ...opts });
	});
}
