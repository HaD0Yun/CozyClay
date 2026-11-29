// A lowvis clip character as a raw track of the Studio's own X Bot skeleton (motion-v4/track: a take v3 in the world
// frame), so the Studio can install it on a cast member like any other take (motion.v4.install).
// The 17 joints of the lowvis figure are X Bot bones with the X Bot's rest places (tools/lowvis/make-rig17.mjs), so
// the track is exact: each of the 17 bones takes the clip joint's world rotation, every other bone (Spine1, the
// shoulders, fingers, toes) keeps its bind rotation, and the 17 joints then stand where the clip has them.
// Browser-safe and node-safe: no three.js, no node:* import.
import xBot from "../../motion3/rigs/x-bot-tpose.json" with { type: "json" };
import { INDEX, JOINT_COUNT, qConj, qMul } from "../rig17.js";

export const TRACK_RIG = "x-bot-tpose";
const BONES = xBot.bones, NAMES = BONES.map(bone => bone.name), JOINT_OF = BONES.map(bone => INDEX[bone.name] ?? -1);

// A hand the clip holds closed (clip.js holds: 1 left, 2 right) curls its finger bones toward the palm: each joint of a
// finger turns about the axis across the palm (rest world Z; the back of the hand faces up, the fingers point out
// along X), the thumb less. So the hold state travels with the take (timing edits, save, export) as the bones do, and
// a look reads it back from the curl of the middle finger (skin-pose.js handsClosed). Angles in degrees per joint 1-3.
const CURL = { Index: [75, 90, 60], Middle: [75, 90, 60], Ring: [75, 90, 60], Pinky: [75, 90, 60], Thumb: [0, 30, 30] };
const axisAngle = (a, deg) => { const h = deg * Math.PI / 360, s = Math.sin(h); return [a[0] * s, a[1] * s, a[2] * s, Math.cos(h)]; };
const rotate = (q, v) => { const u = qMul(qMul(q, [v[0], v[1], v[2], 0]), qConj(q)); return [u[0], u[1], u[2]]; };
/** Per bone: { bit, local } where the bone is a finger joint (bit: the holds bit of its hand), local its bind turn
 *  curled; else null. The curl axis is rest world Z in the bone's own frame; left fingers (out along +X) turn by
 *  -angle, right fingers (along -X) by +angle, both toward the palm (-Y). */
const FINGER_CURL = BONES.map(bone => {
	const m = /^(Left|Right)Hand(Thumb|Index|Middle|Ring|Pinky)([123])$/.exec(bone.name);
	if (!m) return null;
	const deg = CURL[m[2]][m[3] - 1] * (m[1] === "Left" ? -1 : 1), axis = rotate(qConj(bone.worldQuat), [0, 0, 1]);
	return { bit: m[1] === "Left" ? 1 : 2, local: qMul(bone.localQuat, axisAngle(axis, deg)) };
});
/** The bind turn (local) of each hand's middle finger's first joint, which handsClosed reads the curl against. */
export const MIDDLE_BIND = Object.fromEntries(["Left", "Right"].map(side => [side, BONES.find(bone => bone.name === `${side}HandMiddle1`).localQuat]));

/**
 * clipTrack(clip, index) -> RawTrack { schema, fps, frameCount, rig, bones, rot, hips, objects } for character `index`
 * of a lowvis.clip.v1: rot holds 65 local quaternions per frame (the Hips one is its world rotation), hips the world
 * place of the Hips joint in metres. objects is empty: the clip's props are not Studio objects here.
 * A character with a scale (clip.js) gives a track with that scale (codec.js): the unit skeleton's motion, its hips
 * divided by the scale, which the Studio plays on the character at that scale.
 */
export function clipTrack(clip, index) {
	const character = clip.characters[index], F = clip.frameCount, B = BONES.length, s = character.scale ?? 1;
	const rot = new Float32Array(F * B * 4), hips = new Float32Array(F * 3), world = new Array(B);
	for (let f = 0; f < F; f++) {
		for (let b = 0; b < B; b++) {
			const bone = BONES[b], j = JOINT_OF[b], at = (f * JOINT_COUNT + j) * 4;
			// a clip joint's quaternion is its world rotation from rest: world = that x the rest world rotation
			world[b] = j >= 0 ? qMul([character.quat[at], character.quat[at + 1], character.quat[at + 2], character.quat[at + 3]], bone.worldQuat)
				: bone.parent < 0 ? bone.worldQuat : qMul(world[bone.parent], bone.localQuat);
			const curl = FINGER_CURL[b] && character.holds?.[f] & FINGER_CURL[b].bit ? FINGER_CURL[b].local : null; // a hand the clip holds closed
			if (curl) world[b] = qMul(world[bone.parent], curl);
			const local = bone.parent < 0 ? world[b] : j >= 0 ? qMul(qConj(world[bone.parent]), world[b]) : curl ?? bone.localQuat;
			const n = Math.hypot(local[0], local[1], local[2], local[3]) || 1;
			for (let k = 0; k < 4; k++) rot[(f * B + b) * 4 + k] = local[k] / n;
		}
		for (let k = 0; k < 3; k++) hips[f * 3 + k] = character.pos[f * JOINT_COUNT * 3 + k] / s; // joint 0 is the Hips
	}
	return { schema: "cozyclay.take.v3", fps: clip.fps ?? 24, frameCount: F, rig: TRACK_RIG, bones: NAMES.slice(), rot, hips, objects: {}, ...(s === 1 ? {} : { scale: s }) };
}
