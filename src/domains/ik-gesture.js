import * as THREE from "three";
import {
	MID_TRACKS,
	solveIk,
	solveEffectorSwing,
	ikPlantFeet,
	solveHipsTranslateToFloor,
	solveHipsTranslate,
	solveSwingAngle,
	applyBodyContact,
} from "../motion/ik.js";
import { chainsChangedBy, clampDragTarget, ikDragTouch, solveDragTarget } from "../motion/ik-drag.js";
import { ikSolvePlantedFeet, keepKneesUp } from "../motion/planted-feet.js";
import { fingersOf, fingerTip, solveFingerGesture } from "../motion/fingers.js";

const probePos = new THREE.Vector3();
const liftTarget = new THREE.Vector3();
const UP = new THREE.Vector3(0, 1, 0);

// Pitch a planted ankle upward so its toes stay above floorY without unplanting the ankle.
function levelPlantedFoot(chain, floorY = 0) {
	const end = chain?.bones[2];
	if (!end?.parent) return false;
	const ankle = end.getWorldPosition(new THREE.Vector3());
	if (ankle.y <= floorY + 1e-4) return false;
	let changed = false;
	for (let pass = 0; pass < 3; pass += 1) {
		let lowest = null;
		end.traverse((node) => {
			if (node === end || !node.isBone) return;
			node.getWorldPosition(probePos);
			if (probePos.y < floorY - 1e-4 && (!lowest || probePos.y < lowest.y)) lowest = probePos.clone();
		});
		if (!lowest) break;
		const v = lowest.sub(ankle), len = v.length();
		if (len < 1e-4) break;
		const axis = v.clone().cross(UP);
		if (axis.lengthSq() < 1e-10) break;
		const angle = Math.asin(Math.min(1, (ankle.y - (ankle.y + v.y)) / len)) - Math.asin(Math.min(1, (ankle.y - floorY) / len));
		if (angle <= 1e-5) break;
		const delta = new THREE.Quaternion().setFromAxisAngle(axis.normalize(), angle);
		const parentQ = end.parent.getWorldQuaternion(new THREE.Quaternion());
		const worldQ = end.getWorldQuaternion(new THREE.Quaternion());
		end.quaternion.copy(parentQ.invert()).multiply(delta).multiply(worldQ);
		end.updateMatrixWorld(true);
		changed = true;
	}
	return changed;
}

// Deepest penetration below floorY across the wrist/ankle and every child bone (fingertips, toes).
// Bind-pose contactHeights only measure T-pose palm/foot thickness, not hanging fingers or pitched toes.
function extremityPenetration(chain, fkJoints, floorY = 0) {
	const end = chain.bones[2];
	const endKey = chain.track.side + (chain.track.kind === "arm" ? "Hand" : "Foot");
	const endHeight = chain.contactHeights?.[endKey] ?? 0;
	end.getWorldPosition(probePos);
	let pen = floorY + endHeight - probePos.y;
	end.traverse((node) => {
		if (node === end || !node.isBone) return;
		node.getWorldPosition(probePos);
		pen = Math.max(pen, floorY - probePos.y);
	});
	if (chain.track.kind === "arm") {
		for (const finger of fingersOf(fkJoints).values()) {
			if (finger.side !== chain.track.side || finger.tip) continue;
			fingerTip(finger, probePos);
			pen = Math.max(pen, floorY - probePos.y);
		}
	}
	return pen;
}

// Lift a hand/foot effector until every child bone clears the floor; re-solve in passes because
// bending the elbow/knee tilts the forearm/shin and its child hand/foot.
function liftExtremityAboveFloor(chain, fkJoints, floorY = 0) {
	if (!chain) return false;
	let changed = false;
	for (let pass = 0; pass < 6; pass += 1) {
		const pen = extremityPenetration(chain, fkJoints, floorY);
		if (pen <= 1e-4) break;
		chain.bones[2].getWorldPosition(liftTarget);
		liftTarget.y += pen;
		solveIk(chain, liftTarget, { exactHinge: true });
		changed = true;
	}
	return changed;
}

function liftAllExtremities(ikChains, ikFkJoints, touch, { skipFeet = false } = {}) {
	if (!ikChains) return;
	for (const [id, chain] of ikChains) {
		let changed = false;
		if (skipFeet && chain.track.kind === "leg") changed = levelPlantedFoot(chain, 0);
		if (liftExtremityAboveFloor(chain, ikFkJoints, 0)) changed = true;
		if (changed) touch(id);
	}
}

// Only the handle solver is shared. Each editor owns its own preview and undo policy.
export function solveHandle({ state, record, kind, trackId, targetWorld, input, bodyContact, footSnap, bodyDrag, open }) {
	const { chains: ikChains, fkJoints: ikFkJoints } = state;
	const touch = id => ikDragTouch(state, record, id);
	const clamp = () => clampDragTarget({ kind, trackId, targetWorld, bodyContact, chains: ikChains, record, bypass: input?.bypass, open });
	if (kind === "finger") {
		const finger = fingersOf(ikFkJoints)?.get(trackId);
		solveFingerGesture(finger, targetWorld, touch);
		if (bodyContact && finger && ikChains) {
			const handId = `${finger.side.toLowerCase()}Hand`;
			if (liftExtremityAboveFloor(ikChains.get(handId), ikFkJoints, 0)) touch(handId);
		}
		return;
	}
	if (kind === "chain") {
		const chain = ikChains?.get(trackId);
		if (!chain) return;
		touch(trackId);
		const clampedTarget = clamp();
		state.targets.set(trackId, clampedTarget.clone());
		solveDragTarget(kind, chain, clampedTarget);
		if (bodyContact && liftExtremityAboveFloor(chain, ikFkJoints, 0)) {
			state.targets.set(trackId, chain.bones[2].getWorldPosition(new THREE.Vector3()));
		}
		return;
	}
	if (kind === "mid") {
		// Mid tracks reference their parent chain through MID_TRACKS.
		const midDef = MID_TRACKS.find((t) => t.id === trackId), chain = midDef ? ikChains?.get(midDef.chain) : null;
		if (!chain) return;
		touch(chain.track.id);
		solveDragTarget(kind, chain, clamp());
		if (bodyContact) liftExtremityAboveFloor(chain, ikFkJoints, 0);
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
		if (bodyContact) liftExtremityAboveFloor(chain, ikFkJoints, 0);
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
			if (bodyContact) keepKneesUp(ikChains, state.plants);
			// the planted re-solve wrote the leg bones — key them too
			touch("leftFoot");
			touch("rightFoot");
		}
		if (bodyContact && ikChains) {
			for (const id of chainsChangedBy(ikChains, () => applyBodyContact(ikChains, ikFkJoints, 0, { skipFeet: footSnap }))) touch(id);
			liftAllExtremities(ikChains, ikFkJoints, touch, { skipFeet: footSnap });
		}
		return;
	}
	// FK swing: targetWorld is the trackball payload { axis, angle,
	// startQuat, startParentQuat } from the drag layer.
	const joint = ikFkJoints?.get(trackId);
	if (!joint || !targetWorld?.axis) return;
	touch(trackId);
	solveSwingAngle(joint, targetWorld.axis, targetWorld.angle, targetWorld.startQuat, targetWorld.startParentQuat);
	if (bodyContact && ikChains) {
		for (const id of chainsChangedBy(ikChains, () => applyBodyContact(ikChains, ikFkJoints, 0))) touch(id);
		liftAllExtremities(ikChains, ikFkJoints, touch);
	}
}
