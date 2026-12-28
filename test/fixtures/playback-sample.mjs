import { fk } from "../../src/motion3/compiler/skeleton.js";

// Three authored poses. Independent playback checks compare world joints
// against forward kinematics, including a non-zero turn and translation.
export function playbackSample(sk, rig) {
	const bones = sk.names;
	const take = { schema: "cozyclay.take.v3", rig, bones, frameCount: 3, rot: [], hips: [] };
	const frames = [0, 0.1, 0.25].map(angle => {
		const quats = bones.map((_, i) => i === sk.index.Hips ? [0, Math.sin(angle), 0, Math.cos(angle)] : [0, 0, 0, 1]);
		const hips = [angle, 1.1, angle * 3];
		take.hips.push(...hips);
		take.rot.push(...quats.flat());
		return fk(sk, quats, hips);
	});
	return { take, frames };
}
