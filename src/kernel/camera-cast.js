// Camera direction's cast readers, shared by playback, export and the agent's receipts, answered by the kernel: the
// viewport module's `castDir.*` methods (crate cc-viewport, cast_direction.rs, the port of camera-direction.js), one
// synchronous JSON call each. Where each named subject stands and how its body is posed at a frame, through the
// session's takes (`clipOf`). The per-frame follow/rail camera of every shot and the stops a chain of camera keys
// makes are the kernel's too (camera-kernel.js: cc-view camera_direction.rs), re-exported here.
//
// A take goes to the module once (by a key kept for that take object) and a cast once while what it holds stays the
// same; each read then names its cast by key. The module keeps the last few of each: a key it let go of is kept again
// and the read asked once more.
import { loadViewWasm } from "./view-wasm.js";

export { buildShotCameraTracks, cameraKeyStops, cameraKeyWarnings } from "./camera-kernel.js";

let kernel = null;
let reason = null;
try {
	kernel = await loadViewWasm();
} catch (error) {
	// no JS answers in its place: every read below throws this reason
	reason = `the kernel's cast readers did not load: ${error?.message ?? error}`;
}

const takeKeys = new WeakMap();
const castKeys = new WeakMap();
let takeCount = 0;
let castCount = 0;

const arrayOf = (value) => (value && typeof value.length === "number" ? Array.from(value) : null);

/** What the readers use of a take: its frames, rig, bone count, hips and turns, and a clip's root channel. */
function takeValue(take) {
	return {
		frameCount: take.frameCount, rig: take.rig, bones: Array.isArray(take.bones) ? take.bones.length : null,
		hips: take.hips ? arrayOf(take.hips) ?? [] : null, rot: take.rot ? arrayOf(take.rot) ?? [] : null,
		root: { frames: take.frames, rootPos: arrayOf(take.rootPos) ?? undefined, anchorFrame: take.anchorFrame, rotationDeg: take.rotationDeg, anchorX: take.anchorX, anchorZ: take.anchorZ },
	};
}

function view(method, params) {
	if (!kernel) throw new Error(reason ?? "the kernel's cast readers are not loaded");
	return kernel.view(method, params);
}

function keepTake(take, key) {
	view("castDir.take", { key, take: takeValue(take) });
}

/** The take's key, sent once (null for no take). */
function takeKey(take) {
	if (!take || typeof take !== "object") return null;
	let key = takeKeys.get(take);
	if (!key) {
		key = `take-${++takeCount}`;
		takeKeys.set(take, key);
		keepTake(take, key);
	}
	return key;
}

/** What root-path.js, the hidden test and the readers read of a character row (never its takes or rig). */
const characterValue = (c) => ({ id: c.id, x: c.x, y: c.y, z: c.z, rot: c.rot, posture: c.posture, model: c.model, scale: c.scale,
	layer: c.layer?.waypoints ? { waypoints: c.layer.waypoints } : undefined, placementKeys: c.placementKeys, hidden: c.hidden, parent: c.parent, attach: c.attach });
const shotValue = (shot) => shot && { id: shot.id, startFrame: shot.startFrame, endFrame: shot.endFrame, subjectIds: shot.subjectIds };

/** The cast's key: sent again when anything it holds is another value than when it was sent. */
function castKey(cast) {
	const { characters = [], objects = [], shots = [], frameCount, fps, activeId = null, clipOf = () => null } = cast;
	const clips = characters.map((entry) => clipOf(entry) ?? null);
	const held = [characters, objects, shots, frameCount, fps, activeId, ...clips];
	const kept = castKeys.get(cast);
	if (kept && kept.held.length === held.length && kept.held.every((value, i) => value === held[i])) return kept;
	const key = kept?.key ?? `cast-${++castCount}`;
	const record = { key, held, send: () => view("castDir.open", { key, cast: { characters: characters.map(characterValue), objects, shots: shots.map(shotValue),
		frameCount, fps, activeId, takes: Object.fromEntries(characters.map((entry, i) => [entry.id, takeKey(clips[i])])) } }), clips, characters };
	castKeys.set(cast, record);
	record.send();
	return record;
}

/** One read of `cast`; a cast or take key the module let go of is kept again and the read asked once more. */
function read(cast, method, params) {
	const record = castKey(cast);
	try {
		return view(method, { cast: record.key, ...params });
	} catch (error) {
		const message = String(error?.message ?? "");
		if (message.startsWith("$take ")) {
			const key = message.slice(6), at = record.clips.findIndex((clip) => clip && takeKeys.get(clip) === key);
			if (at < 0) throw error;
			keepTake(record.clips[at], key);
		} else if (message.startsWith("$cast ")) record.send();
		else throw error;
		return view(method, { cast: record.key, ...params });
	}
}

/** Sample every named visible member through its own take, placement and parent carry. */
export function createShotSubjectSampler(cast) {
	return (shot, frame) => {
		const byId = new Map(cast.characters.map((entry) => [entry.id, entry]));
		return read(cast, "castDir.subjects", { shot: shotValue(shot) ?? null, frame }).map(({ id, placed, carried }) => ({ ...byId.get(id), ...(placed ?? {}), ...carried }));
	};
}

/** The posed joints of every named subject of the shot at a frame, or null when one of them has no take v3 body. A character
 * that rides an object has its joints carried the way its point on the subject track is (createShotSubjectSampler). */
export function createShotSubjectBodies(cast) {
	return (frame) => read(cast, "castDir.bodies", { frame });
}

/** A camera anchor for each absolute frame; null means no named visible target. */
export function shotSubjectTrack(cast) {
	return read(cast, "castDir.track", {});
}

/**
 * One cast member's aim point at a frame: a character's chest where its take
 * (or placement) puts it, an object's middle where its route (or placement)
 * puts it. clipOf(character) is the take the character plays.
 */
export function castAimPoint(id, frame, cast) {
	return read(cast, "castDir.aimPoint", { id, frame });
}

/** A cast member's joints at a frame, posed by its take v3 and placed where the character stands (null without one). */
export function castBodyPoints(id, frame, cast) {
	return read(cast, "castDir.bodyPoints", { id, frame });
}

/** The follow subject's path, where its take v3 moves its body rather than its root (a follow or
 * aimless rail camera keeps up with the walk); any other subject keeps the path it has. */
export function followSubjectTrack(subjectTrack, subjectId, cast) {
	if (!subjectTrack) return subjectTrack;
	return read(cast, "castDir.follow", { track: subjectTrack, id: subjectId }) ?? subjectTrack;
}
