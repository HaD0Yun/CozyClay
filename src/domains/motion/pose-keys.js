// Pose mode's keying, for the motion owner (domains/motion.js): the rig as it plays at a frame and the placement track
// (motion/placement-keys.js). The key bar's K is the kernel's (src/kernel/pose-kernel.js key).
import * as THREE from "three";
import { REST_BONES } from "../../app-stage.jsx";
import { ikEvaluate, resolveIkRig } from "../../motion/ik.js";
import { playTakeFrame as applyTakeFrame } from "../../character-playback.js";
import { DEFAULT_POSE, restoreBindPositions, applyPose, applyHipsOffset } from "../../poses.js";
import { restFingers } from "../../motion/fingers.js";
import { PLACEMENT_TRACK } from "../../motion/placement-keys.js";

/** ports: { appContext, rigFor(id), visibleMotion(id), editKeys(id, mutate) }. */
export function createPoseKeys({ appContext, rigFor, visibleMotion, editKeys }) {
	// The rig as it plays at frame `at`: the take or the stage pose, then the IK keys (project; Pose mode's Fill reads keyed frames).
	function poseRig(id, rig, resolved, state, take, at) {
		restFingers(resolved.fkJoints); if (take) applyTakeFrame(rig, take, Math.min(at, take.frames - 1));
		else {
			const character = appContext.storeDomain('cast').read().find(entry => entry.id === id);
			restoreBindPositions(rig); applyPose(rig, { ...REST_BONES, ...(character?.pose ?? DEFAULT_POSE).bones });
			applyHipsOffset(rig, character?.pose?.rootY ?? 0);
		}
		ikEvaluate(resolved.chains, state, at, resolved.fkJoints, take ? 6 : 0);
	}
	function poseRigAt(id, at) {
		const rig = rigFor(id), resolved = rig && resolveIkRig(rig), state = appContext.shared.ikStatesRef.current.get(id);
		if (!resolved || !state) return null;
		poseRig(id, rig, resolved, state, visibleMotion(id), at); rig.updateMatrixWorld(true);
		return rig;
	}
	function setPlacementKey(id, at, placement) {
		editKeys(id, state => {
			if (!state.keys.has(at)) state.keys.set(at, new Map());
			state.keys.get(at).set(PLACEMENT_TRACK, { q: null, p: new THREE.Vector3(placement.x, placement.rot, placement.z) });
		});
	}
	return { poseRig, poseRigAt, setPlacementKey };
}
