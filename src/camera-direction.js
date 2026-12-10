// Camera direction's cast readers, shared by playback, export and the agent's receipts: where each named subject stands
// and how its body is posed at a frame. The per-frame follow/rail camera of every shot and the stops a chain of camera
// keys makes are the kernel's (src/kernel/camera-kernel.js: cc-view camera_direction.rs), re-exported here.

import { shotAtFrame, placementAt, carriedPointAt, sceneObjectCarryMatrixAt } from "./kernel/camera-kernel.js";
import { objectTransformAt } from "./object-path.js";
import { sampleAt } from "./sample-at.js";
import { bodyScale } from "./lowvis/studio/figure.js";
import { SUBJECT_HEIGHT_M } from "./shot.js";
import { skeletonFor, fkPoints } from "./kernel/rig-kernel.js";
import { shotSubjects, subjectsCenter } from "./shot-subjects.js";

export { buildShotCameraTracks, cameraKeyStops, cameraKeyWarnings } from "./kernel/camera-kernel.js";

const DEG = Math.PI / 180;
/** where a take v3 puts the hips at frame f (its nearest frame, clamped): [x, y, z] in the character's placement frame */
const takeHips = (take, f) => {
	const ff = Math.max(0, Math.min(take.frameCount - 1, Math.round(f))) * 3;
	return [take.hips[ff], take.hips[ff + 1], take.hips[ff + 2]];
};
/** where a character's aim sits on its body: chest height, as a share of its stature, or above a take's hips */
const CHEST = 0.75, HIPS_TO_CHEST = 0.35;

/** Sample every named visible member through its own take, placement and parent carry. */
export function createShotSubjectSampler(cast) {
	const objects = new Map(cast.objects.map(object => [object.id, object]));
	return (shot, frame) => shotSubjects(shot, cast.characters, cast.activeId, cast.objects).map(entry => {
		const point = castAimPoint(entry.id, frame, cast);
		const placed = placementAt(entry, frame, { shotAt: at => shotAtFrame(cast.shots, at) });
		const carried = carriedPointAt(objects, entry.parent, { x: point.x, y: entry.y ?? 0, z: point.z }, frame, { frameCount: cast.frameCount, fps: cast.fps });
		return { ...entry, ...placed, ...carried };
	});
}

/** The posed joints of every named subject of the shot at a frame, or null when one of them has no take v3 body. A character
 * that rides an object has its joints carried the way its point on the subject track is (createShotSubjectSampler). */
export function createShotSubjectBodies(cast) {
	const objects = new Map(cast.objects.map(object => [object.id, object])), take = { frameCount: cast.frameCount, fps: cast.fps };
	return frame => {
		const bodies = shotSubjects(shotAtFrame(cast.shots, frame), cast.characters, cast.activeId, cast.objects).map(entry => {
			const points = castBodyPoints(entry.id, frame, cast), e = points && entry.parent ? sceneObjectCarryMatrixAt(objects, entry.parent, frame, take)?.elements : null;
			return e ? points.map(([x, y, z]) => [e[0] * x + e[4] * y + e[8] * z + e[12], e[1] * x + e[5] * y + e[9] * z + e[13], e[2] * x + e[6] * y + e[10] * z + e[14]]) : points;
		});
		return bodies.length && bodies.every(Boolean) ? bodies.flat() : null;
	};
}

/** A camera anchor for each absolute frame; null means no named visible target. */
export function shotSubjectTrack(cast) {
	const subjectsAt = createShotSubjectSampler(cast);
	return Array.from({ length: Math.max(1, cast.frameCount) }, (_, frame) => subjectsCenter(subjectsAt(shotAtFrame(cast.shots, frame), frame)));
}

/**
 * One cast member's aim point at a frame: a character's chest where its take
 * (or placement) puts it, an object's middle where its route (or placement)
 * puts it. clipOf(character) is the take the character plays.
 */
export function castAimPoint(id, frame, { characters = [], objects = [], shots = [], clipOf = () => null, frameCount, fps }) {
	const character = characters.find((entry) => entry.id === id);
	if (character) {
		const clip = clipOf(character), scale = bodyScale(character), yaw = (character.rot ?? 0) * DEG;
		// A take v3 moves the hips in the character's placement frame, not its root.
		if (clip?.hips) {
			const [x, y, z] = takeHips(clip, frame);
			return { x: character.x + (x * Math.cos(yaw) + z * Math.sin(yaw)) * scale, y: (character.y ?? 0) + (y + HIPS_TO_CHEST) * scale, z: character.z + (-x * Math.sin(yaw) + z * Math.cos(yaw)) * scale };
		}
		const at = placementAt(character, frame, { shotAt: (at) => shotAtFrame(shots, at),
			takeRoot: clip ? sampleAt({ frameCount: clip.frames, motion: clip }, null, frame).subject : null });
		return { x: at.x, y: (character.y ?? 0) + CHEST * SUBJECT_HEIGHT_M * scale, z: at.z };
	}
	const object = objects.find((entry) => entry.id === id);
	if (!object) return null;
	const at = objectTransformAt(object, frame, { frameCount, fps }) ?? object;
	return { x: at.x, y: at.y + ((object.height ?? 0) * (object.scaleY ?? 1)) / 2, z: at.z };
}

/** A cast member's joints at a frame, posed by its take v3 and placed where the character stands (null without one). */
export function castBodyPoints(id, frame, { characters = [], clipOf = () => null }) {
	const character = characters.find((entry) => entry.id === id), clip = character && clipOf(character);
	const sk = clip?.hips && clip.rot && Array.isArray(clip.bones) ? skeletonFor(clip.rig ?? character.model) : null;
	if (!sk || sk.names.length !== clip.bones.length) return null;
	const B = clip.bones.length, f = Math.max(0, Math.min(clip.frameCount - 1, Math.round(frame)));
	const quats = Array.from({ length: B }, (_, b) => Array.from(clip.rot.subarray((f * B + b) * 4, (f * B + b) * 4 + 4)));
	const scale = bodyScale(character), yaw = (character.rot ?? 0) * DEG, c = Math.cos(yaw), s = Math.sin(yaw);
	return fkPoints(sk, quats, takeHips(clip, f)).P.filter(Boolean).map(([x, y, z]) => [character.x + (x * c + z * s) * scale, (character.y ?? 0) + y * scale, character.z + (-x * s + z * c) * scale]);
}

/** The follow subject's path, where its take v3 moves its body rather than its root (a follow or
 * aimless rail camera keeps up with the walk); any other subject keeps the path it has. */
export function followSubjectTrack(subjectTrack, subjectId, cast) {
	const character = cast.characters?.find((entry) => entry.id === subjectId);
	if (!subjectTrack || !character || !cast.clipOf(character)?.hips) return subjectTrack;
	return subjectTrack.map((point, frame) => castAimPoint(subjectId, frame, cast) ?? point);
}
