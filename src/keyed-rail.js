import { buildRail, craneHeightAt, railPoint } from "./camera-follow.js";
import { cameraMoveAt, captureFraming, EASES, shortestArc } from "./camera-move.js";
import { applyRailHead, railTurnAt } from "./camera-rail-head.js";
import { RAIL_FOLLOW_MIN_FRAMES } from "./camera-rail-schedule.js";
import { timingProgress } from "./speed-envelope.js";

// Keep the authored camera keys as the source of timing, framing and fine
// motion. A few crane handles let the editor bend the whole move, including
// sections with many keys for shake, without baking a second take.
// Camera-key arrays are immutable in the shot editor. Keep the derived path
// beside the array so RailFocus and source restoration do not rebuild the
// same distance table on every render. The position snapshot also detects a
// caller that mutates an existing array in place, preserving the old result.
const PATH_CACHE = new WeakMap();

function samePositions(keys, snapshot) {
	if (snapshot.length !== keys.length * 3) return false;
	for (let i = 0; i < keys.length; i++) {
		const pos = keys[i].framing.pos, offset = i * 3;
		if (snapshot[offset] !== pos.x || snapshot[offset + 1] !== pos.y || snapshot[offset + 2] !== pos.z) return false;
	}
	return true;
}

function pathOf(keys) {
	const cached = PATH_CACHE.get(keys);
	if (cached && samePositions(keys, cached.positions)) return cached.path;
	const positions = keys.map(key => key.framing.pos);
	const positionsSnapshot = new Float64Array(positions.length * 3);
	for (let i = 0; i < positions.length; i++) {
		const pos = positions[i], offset = i * 3;
		positionsSnapshot[offset] = pos.x;
		positionsSnapshot[offset + 1] = pos.y;
		positionsSnapshot[offset + 2] = pos.z;
	}
	const distances = [0];
	for (let i = 1; i < positions.length; i++) {
		const a = positions[i - 1], b = positions[i];
		distances.push(distances[i - 1] + Math.hypot(b.x - a.x, b.z - a.z));
	}
	const length = distances.at(-1);
	if (!(length > 0.001)) {
		PATH_CACHE.set(keys, { path: null, positions: positionsSnapshot });
		return null;
	}
	const progress = distances.map(d => d / length);
	const segments = keys.length > 4 ? 4 : 2;
	const points = Array.from({ length: segments + 1 }, (_, i) => {
		const t = i / segments;
		let j = 1;
		while (progress[j] < t) j++;
		const u = (t - progress[j - 1]) / (progress[j] - progress[j - 1] || 1);
		const y = positions[j - 1].y + u * (positions[j].y - positions[j - 1].y);
		return { t, height: Math.max(0.1, i === segments ? positions.at(-1).y : y) };
	});
	// Sample dense recordings by distance: picking every nth frame can erase
	// an entire out-and-back move. Give even a short push a centre to bend.
	const guide = { points: positions, cumLen: distances, length };
	const stops = positions.length > 61 ? Array.from({ length: 61 }, (_, i) => i / 60)
		: [...new Set([...progress, ...points.map(p => p.t)])].sort((a, b) => a - b);
	const cameraRail = stops.map(t => railPoint(guide, t * length));
	const path = { cameraRail, craneHeight: { points }, progress };
	PATH_CACHE.set(keys, { path, positions: positionsSnapshot });
	return path;
}

export function railFromKeys(shot) {
	if (shot.endFrame - shot.startFrame + 1 < RAIL_FOLLOW_MIN_FRAMES || !shot.cameraKeys?.length) return null;
	const path = pathOf(shot.cameraKeys);
	return path && {
		mode: "rail",
		keyedRail: true,
		cameraRail: path.cameraRail.map(({ x, z }) => ({ x, z })),
		craneHeight: { points: path.craneHeight.points.map(point => ({ ...point })) },
	};
}

// Only apply the difference between the editable rail and its original shape.
// This preserves the exact keyed view even with no character in the scene.
export function keyedRailTrack(keys, camera, rail, from, length, filmback) {
	const base = pathOf(keys);
	const original = base && buildRail(base.cameraRail);
	if (!original) return null;
	let index = 1;
	return Array.from({ length }, (_, offset) => {
		const frame = from + (camera.dollyTiming && length > 1 ? timingProgress(camera.dollyTiming, offset / (length - 1)) * (length - 1) : offset);
		while (index < keys.length - 1 && keys[index].frame < frame) index++;
		const a = keys[index - 1], b = keys[index];
		const ease = EASES[a.ease] ?? EASES.easeInOut;
		const u = ease(Math.max(0, Math.min(1, (frame - a.frame) / (b.frame - a.frame))));
		const t = base.progress[index - 1] + u * (base.progress[index] - base.progress[index - 1]);
		const view = cameraMoveAt([a, b], { x: 0, z: 0 }, frame, filmback);
		const s = t * rail.length, before = railPoint(original, t * original.length), after = railPoint(rail, s);
		return { ...view, s, pos: {
			x: view.pos.x + (after.x - before.x),
			y: view.pos.y + (craneHeightAt(camera.craneHeight, t) - craneHeightAt(base.craneHeight, t)),
			z: view.pos.z + (after.z - before.z),
		} };
	});
}

// A cut or trim changes the rail's time span. Copying the whole rail into
// both halves would restart the move. Sample the retained path once, keeping
// the original keys and only inserting keys where a bend needs them.
export function sliceKeyedRail(source, start, end) {
	const { camera, cameraKeys, startFrame, endFrame } = source;
	if (!camera?.keyedRail || camera.mode !== "rail" || camera.aim || source.subjectIds?.length || camera.railFollow?.mode === "off") return null;
	const rail = buildRail(camera.cameraRail);
	const track = rail && keyedRailTrack(cameraKeys, camera, rail, startFrame, endFrame - startFrame + 1);
	if (!track) return null;
	const old = new Map(cameraKeys.map(key => [key.frame, key]));
	const sample = frame => {
		const offset = Math.max(0, Math.min(track.length - 1, frame - startFrame));
		const raw = track[offset], aim = camera.aimTake?.samples[offset - camera.aimTake.startFrame];
		const view = applyRailHead(raw, camera.head, railTurnAt(camera.craneHeight, raw.s / rail.length));
		return { id: old.get(frame)?.id, frame, ease: "linear", framing: captureFraming({ ...view, ...aim }) };
	};
	const keys = [sample(start)];
	function append(b) {
		const a = keys.at(-1);
		for (let frame = a.frame + 1; frame < b.frame; frame++) {
			const guess = cameraMoveAt([a, b], { x: 0, z: 0 }, frame), actual = sample(frame).framing;
			if (Math.hypot(guess.pos.x - actual.pos.x, guess.pos.y - actual.pos.y, guess.pos.z - actual.pos.z) > 0.001
				|| Math.abs(shortestArc(guess.yaw, actual.yaw)) > 0.0001 || Math.abs(guess.pitch - actual.pitch) > 0.0001
				|| Math.abs(guess.fovDeg - actual.fovDeg) > 0.001 || Math.abs((guess.rollDeg ?? 0) - (actual.rollDeg ?? 0)) > 0.001) {
				append(sample(Math.floor((a.frame + b.frame) / 2)));
				append(b);
				return;
			}
		}
		keys.push(b);
	}
	for (const key of cameraKeys) if (key.frame > start && key.frame < end) append(sample(key.frame));
	if (end > start) append(sample(end));
	return keys;
}
