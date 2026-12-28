// The motion a 3.x project carries. Its agent wrote most takes out frame by frame (spec.raw, cozyclay.raw-track.v1: little-endian
// numbers in base64), so they play without the compiler that made them. A take that is only a recipe has nothing to play.
import { apply, matFromQuat, mul, quatFromMat, ry, sub } from "../../motion3/compiler/math.js";
import { skeletonFor } from "../../motion3/rigs/index.js";
import { applyBaked } from "../../motion3/take-baked.js";
import { renderTakeEdit } from "../../motion3/take-edit.js";

const bytesOf = text => Uint8Array.from(atob(text), character => character.charCodeAt(0));

function floats(text, count) {
	const bytes = bytesOf(text), view = new DataView(bytes.buffer);
	if (bytes.length !== count * 4) throw new Error("Damaged motion data.");
	const out = Float32Array.from({ length: count }, (_, i) => view.getFloat32(i * 4, true));
	if (!out.every(Number.isFinite)) throw new Error("Damaged motion data.");
	return out;
}

/** The tracks of the things a take carries or shows, in world space. */
function objectTracks(objects, frames) {
	return Object.fromEntries(Object.entries(objects ?? {}).map(([id, { pos, quat, vis }]) => [id, {
		...(pos && { pos: floats(pos, frames * 3), quat: floats(quat, frames * 4), world: new Uint8Array(frames).fill(1) }),
		...(vis && { vis: bytesOf(vis) }),
	}]));
}

// The track is in the world. The character stands at the take's placement, so its hips are brought into that frame,
// in the size of the body the take was made for. Every other bone is local already.
function decode({ rig, spec: { raw }, placement, edit, baked }) {
	const names = skeletonFor(rig)?.names;
	if (!names || raw.rig !== rig || raw.bones?.length !== names.length || raw.bones.some((name, i) => name !== names[i])) throw new Error("Unknown motion skeleton.");
	const frames = raw.frames, hip = names.indexOf("Hips"), turn = ry(-placement.yaw), origin = placement.position.map(v => v / (raw.scale ?? 1));
	const rot = floats(raw.rot, frames * names.length * 4), hips = floats(raw.hips, frames * 3);
	for (let f = 0; f < frames; f++) {
		const at = (f * names.length + hip) * 4;
		if (placement.yaw) rot.set(quatFromMat(mul(turn, matFromQuat(rot.subarray(at, at + 4)))), at);
		hips.set(apply(turn, sub(hips.subarray(f * 3, f * 3 + 3), origin)), f * 3);
	}
	return renderTakeEdit(applyBaked({ schema: "cozyclay.take.v3", rig, bones: names, frameCount: frames, frames, rot, hips, objects: objectTracks(raw.objects, frames), edit, baked }));
}

const decoded = new WeakMap();
/** The take of a character's saved motion as playTakeFrame plays it, or null where there is none that can play. */
export function savedTake(source) {
	if (!source?.spec.raw) return null;
	if (!decoded.has(source)) {
		let take = null;
		try { take = decode(source); }
		catch (error) { console.warn("CozyClay: a saved motion cannot play.", error); }
		decoded.set(source, take);
	}
	return decoded.get(source);
}

/** What the takes of a cast move, for object-travel.js: object ID to its track. */
export const savedTracks = characters => new Map(characters.flatMap(({ id, motionTake }) => {
	const take = savedTake(motionTake);
	return Object.entries(take?.objects ?? {}).map(([object, track]) => [object, { frameCount: take.frameCount, characterId: id, ...track }]);
}));

/** How many characters of a project have a saved motion that cannot play here. */
export const lostMotions = document => document.scenes.flatMap(scene => scene.stage.characters).filter(({ motionTake }) => motionTake && !savedTake(motionTake)).length;
