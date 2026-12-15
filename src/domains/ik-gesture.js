import {
	MID_TRACKS,
	solveEffectorSwing,
	ikPlantFeet,
	solveHipsTranslateToFloor,
	solveHipsTranslate,
	solveSwingAngle,
	ikSolvePlantedFeet,
	applyBodyContact,
} from "../motion/ik.js";
import { chainsChangedBy, clampDragTarget, ikDragTouch, solveDragTarget } from "../motion/ik-drag.js";
import { fingersOf, solveFingerGesture } from "../motion/fingers.js";

// Only the handle solver is shared. Each editor owns its own preview and undo policy.
export function solveHandle({ state, record, kind, trackId, targetWorld, input, bodyContact, footSnap, bodyDrag, open }) {
	const { chains: ikChains, fkJoints: ikFkJoints } = state;
	const touch = id => ikDragTouch(state, record, id);
	const clamp = () => clampDragTarget({ kind, trackId, targetWorld, bodyContact, chains: ikChains, record, bypass: input?.bypass, open });
	if (kind === "finger") return solveFingerGesture(fingersOf(ikFkJoints)?.get(trackId), targetWorld, touch);
	if (kind === "chain") {
		const chain = ikChains?.get(trackId);
		if (!chain) return;
		touch(trackId);
		const clampedTarget = clamp();
		state.targets.set(trackId, clampedTarget.clone());
		solveDragTarget(kind, chain, clampedTarget);
		return;
	}
	if (kind === "mid") {
		// Mid tracks reference their parent chain through MID_TRACKS.
		const midDef = MID_TRACKS.find((t) => t.id === trackId), chain = midDef ? ikChains?.get(midDef.chain) : null;
		if (!chain) return;
		touch(chain.track.id);
		solveDragTarget(kind, chain, clamp());
		return;
	}
	// Effector swing: the rotation ring on a focused hand/foot. Rotates
	// only the end bone — the solved limb position is untouched — and the
	// bake on drag end now stores b2's quaternion with the chain's.
	if (kind === "swing") {
		const chain = ikChains?.get(trackId);
		if (!chain || !targetWorld?.axis) return;
		touch(trackId);
		solveEffectorSwing(chain, targetWorld.axis, targetWorld.angle, targetWorld.startQuat, targetWorld.startParentQuat);
		return;
	}
	// Body root (hips): arrow drags translate ({ worldDelta, startLocalPos
	// }), the centre sphere swings ({ axis, angle, startQuat, ... }). With
	// foot snap ON the feet stay at the positions captured when the drag
	// started — the legs re-solve after every hips transform so the knees
	// bend instead of the feet sinking through the floor.
	if (kind === "body") {
		const joint = ikFkJoints?.get(trackId);
		if (!joint) return;
		touch(trackId);
		if (footSnap && !bodyDrag.current && ikChains) {
			// Capture the plant points once, BEFORE the first hips move.
			ikPlantFeet(ikChains, state);
			bodyDrag.current = true;
		}
		if (targetWorld?.worldDelta && targetWorld?.startLocalPos) {
			if (bodyContact) solveHipsTranslateToFloor(joint, targetWorld.worldDelta, targetWorld.startLocalPos, 0, ikChains?.get("leftHand")?.contactHeights, ikChains?.get("leftHand")?.contactRadii);
			else solveHipsTranslate(joint, targetWorld.worldDelta, targetWorld.startLocalPos);
		} else if (targetWorld?.axis) solveSwingAngle(joint, targetWorld.axis, targetWorld.angle, targetWorld.startQuat, targetWorld.startParentQuat);
		if (footSnap && ikChains) {
			ikSolvePlantedFeet(ikChains, state);
			// the planted re-solve wrote the leg bones — key them too
			touch("leftFoot");
			touch("rightFoot");
		}
		if (bodyContact && ikChains) {
			for (const id of chainsChangedBy(ikChains, () => applyBodyContact(ikChains, ikFkJoints, 0, { skipFeet: footSnap }))) touch(id);
		}
		return;
	}
	// FK swing: targetWorld is the trackball payload { axis, angle,
	// startQuat, startParentQuat } from the drag layer.
	const joint = ikFkJoints?.get(trackId);
	if (!joint || !targetWorld?.axis) return;
	touch(trackId);
	solveSwingAngle(joint, targetWorld.axis, targetWorld.angle, targetWorld.startQuat, targetWorld.startParentQuat);
}
