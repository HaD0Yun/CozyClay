// The two halves of a split shot show what the shot showed: each takes its part of the camera's move, not the whole of it.
import { buildRail, craneHeightAt, railPoint } from "./camera-follow.js";
import { captureFraming, shortestArc } from "./camera-move.js";
import { createCameraBlock, updateCameraBlock } from "./camera-block.js";
import { railTurnAt } from "./camera-rail-head.js";
import { RAIL_FOLLOW_MIN_FRAMES } from "./camera-rail-schedule.js";
import { ENVELOPE_POINTS, createTiming } from "./speed-envelope.js";
import { createStableItemId } from "./stable-items.js";
import { sameJson } from "./same-json.js";

const strays = (a, b) => Math.hypot(a.pos.x - b.pos.x, a.pos.y - b.pos.y, a.pos.z - b.pos.z) > 0.003
	|| Math.abs(shortestArc(a.yaw, b.yaw)) > 0.0005 || Math.abs(a.pitch - b.pitch) > 0.0005
	|| Math.abs(a.fovDeg - b.fovDeg) > 0.02 || Math.abs((a.rollDeg ?? 0) - (b.rollDeg ?? 0)) > 0.02;

/** Even keys from one frame to another, as many as the camera of `at(frame)` needs. `play(keys, frame)` is how keys are shown. */
function fit(from, to, at, play) {
	const key = frame => ({ id: createStableItemId("camera-key"), frame, ease: "linear", framing: captureFraming(at(frame)) });
	const keys = [key(from)];
	const reach = b => {
		const a = keys.at(-1);
		for (let frame = a.frame + 1; frame < b.frame; frame++) if (strays(play([a, b], frame), at(frame))) {
			reach(key(Math.floor((a.frame + b.frame) / 2)));
			return reach(b);
		}
		keys.push(b);
	};
	if (to > from) reach(key(to));
	return keys.length === 2 && sameJson(keys[0].framing, keys[1].framing) ? keys.slice(0, 1) : keys;
}

/** The keys of a move between two frames. A stretch that is cut through gets keys of its own, so that it keeps its pace. */
function keysPart(keys, start, end, play) {
	const inside = keys.filter(key => key.frame >= start && key.frame <= end), at = frame => play(keys, frame);
	const before = keys.findLast(key => key.frame < start), after = keys.find(key => key.frame > end);
	const next = inside[0] ?? after, last = inside.at(-1) ?? before;
	const lead = before && next?.frame !== start ? fit(start, inside[0]?.frame ?? end, at, play) : [];
	const tail = after && inside.length && last.frame !== end ? fit(last.frame, end, at, play).slice(1) : [];
	const own = inside.map((key, index) => tail.length && index === inside.length - 1 ? { ...key, ease: "linear" } : key);
	if (!before && !inside.length) return fit(start, start, at, play);
	return [...inside.length && lead.length > 1 ? lead.slice(0, -1) : lead, ...own, ...tail];
}

/** The part of a drawn rail that the dolly covers in these samples: its piece of the line, its height there and its pace. */
function railPart(camera, samples) {
	const rail = buildRail(camera.cameraRail), from = samples[0].s, to = samples.at(-1).s;
	if (!(to - from > 1e-3)) return camera;
	const inside = rail.points.filter((_, i) => rail.cumLen[i] > from + 1e-3 && rail.cumLen[i] < to - 1e-3);
	const crane = camera.craneHeight, t0 = from / rail.length, t1 = to / rail.length, frames = samples.length - 1;
	const mark = (t, point) => ({ ...point, t: (t - t0) / (t1 - t0), height: craneHeightAt(crane, t), ...railTurnAt(crane, t) });
	// The height between marks is a curve through all of them: the part needs a few more to keep its own piece of it.
	const flat = crane?.points.every(({ height, yawDeg, pitchDeg }) => height === crane.points[0].height && !yawDeg && !pitchDeg);
	const own = crane?.points.filter(({ t }) => t > t0 + 0.02 && t < t1 - 0.02) ?? [];
	const more = flat ? [] : [1, 2, 3, 4, 5].map(i => t0 + ((t1 - t0) * i) / 6).filter(t => own.every(point => Math.abs(point.t - t) > (t1 - t0) / 12));
	const marks = crane && [{ ...mark(t0), height: flat ? crane.points[0].height : samples[0].pos.y }, ...[...own, ...more.map(t => ({ t }))].sort((a, b) => a.t - b.t).slice(0, 6).map(point => mark(point.t, point)), mark(t1)];
	const pace = Array.from({ length: ENVELOPE_POINTS }, (_, i) => {
		const at = Math.min(frames - 1, Math.floor((i / (ENVELOPE_POINTS - 1)) * frames));
		return (samples[at + 1].s - samples[at].s) * frames / (to - from);
	});
	return createCameraBlock({ ...camera,
		cameraRail: [railPoint(rail, from), ...inside, railPoint(rail, to)].map(({ x, z }) => ({ x, z })),
		craneHeight: crane && { ...crane, points: marks },
		dollyTiming: camera.dollyTiming || pace.some(value => Math.abs(value - 1) > 0.02) ? createTiming({ cuts: [], envelopes: [pace] }) : null,
	});
}

/**
 * One half of a split shot, with its part of the source's move. `play(keys, frame)` shows camera keys as this shot does,
 * `track` holds the camera of its rail by frame. A rail that rides only some of the shot, or a rail bent out of keys
 * (cuts.js), is left as it was cut.
 */
export function withOwnMove(half, source, { play, track }) {
	const { startFrame: start, endFrame: end } = half, { mode, keyedRail } = source.camera;
	if (mode === "keys") {
		if (source.cameraKeys.every(key => sameJson(key.framing, source.cameraKeys[0].framing))) return half;
		return { ...half, cameraKeys: keysPart(source.cameraKeys, start, end, play) };
	}
	const samples = track?.slice(source.startFrame, source.endFrame + 1);
	if (mode !== "rail" || keyedRail || !samples?.length || samples.some(sample => !Number.isFinite(sample?.s))) return half;
	if (end - start + 1 < RAIL_FOLLOW_MIN_FRAMES) {
		return { ...half, camera: updateCameraBlock(half.camera, { mode: "keys", cameraRail: null, railFollow: null, craneHeight: null, dollyTiming: null }),
			cameraKeys: fit(start, end, frame => ({ fovDeg: half.cameraKeys[0]?.framing.fovDeg ?? 40, ...track[frame] }), play) };
	}
	return { ...half, camera: railPart(half.camera, track.slice(start, end + 1)) };
}
