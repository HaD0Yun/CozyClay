// Body contact in Pose mode keeps every bone of the hands (including fingertips)
// and feet (including toes) above the floor during hips, limb and swing drags,
// while leaving planted ankles on the floor when Foot lock is on.
import assert from "node:assert/strict";
import * as THREE from "three";
import { createIkState, resolveIkRig } from "../../src/motion/ik.js";
import { solveHandle } from "../../src/domains/ik-gesture.js";

function makeRigWithFingers() {
	const rig = new THREE.Object3D();
	rig.scale.setScalar(0.01);
	const mk = (name, parent, x, y, z) => {
		const b = new THREE.Bone();
		b.name = name;
		b.position.set(x, y, z);
		parent.add(b);
		return b;
	};
	const hips = mk("mixamorigHips", rig, 0, 100, 0);
	const spine = mk("mixamorigSpine", hips, 0, 15, 0);
	const chest = mk("mixamorigSpine1", spine, 0, 15, 0);
	mk("mixamorigSpine2", chest, 0, 15, 0);
	const neck = mk("mixamorigNeck", chest, 0, 30, 0);
	const head = mk("mixamorigHead", neck, 0, 15, 0);
	mk("mixamorigHeadTop_End", head, 0, 20, 0);
	for (const [side, s] of [["Left", 1], ["Right", -1]]) {
		const sh = mk(`mixamorig${side}Shoulder`, chest, 10 * s, 25, 0);
		const arm = mk(`mixamorig${side}Arm`, sh, 10 * s, -10, 0);
		// Arms hanging downward so fingertips extend ~18 cm below the wrist.
		const fore = mk(`mixamorig${side}ForeArm`, arm, 0, -28, 0);
		const hand = mk(`mixamorig${side}Hand`, fore, 0, -26, 0);
		const idx1 = mk(`mixamorig${side}HandIndex1`, hand, 0, -9, 1);
		const idx2 = mk(`mixamorig${side}HandIndex2`, idx1, 0, -3.5, 0);
		const idx3 = mk(`mixamorig${side}HandIndex3`, idx2, 0, -3, 0);
		mk(`mixamorig${side}HandIndex4`, idx3, 0, -2.5, 0);
		const up = mk(`mixamorig${side}UpLeg`, hips, 10 * s, 0, 0);
		const leg = mk(`mixamorig${side}Leg`, up, 0, -45, 0);
		const foot = mk(`mixamorig${side}Foot`, leg, 0, -45, 0);
		const toe = mk(`mixamorig${side}ToeBase`, foot, 0, -10, 12);
		mk(`mixamorig${side}Toe_End`, toe, 0, 0, 8);
	}
	rig.updateMatrixWorld(true);
	return rig;
}

const worldY = (rig, suffix) => {
	let hit = null;
	rig.traverse((node) => { if (!hit && node.isBone && node.name.endsWith(suffix)) hit = node; });
	return hit.getWorldPosition(new THREE.Vector3()).y;
};

function fresh() {
	const rig = makeRigWithFingers();
	const resolved = resolveIkRig(rig);
	const state = { ...createIkState(), ...resolved, rig };
	return { rig, state, record: { frame: 0, ids: new Set() }, bodyDrag: { current: false } };
}

// 1. Lowering hips with bodyContact ON and footSnap OFF keeps fingertips and toes >= 0.
{
	const { rig, state, record, bodyDrag } = fresh();
	const hips = state.fkJoints.get("hips");
	solveHandle({
		state, record, kind: "body", trackId: "hips",
		targetWorld: { worldDelta: new THREE.Vector3(0, -0.95, 0), startLocalPos: hips.bone.position.clone() },
		bodyContact: true, footSnap: false, bodyDrag,
	});
	assert.ok(worldY(rig, "LeftHandIndex4") >= -0.001, `left fingertip went below floor: ${worldY(rig, "LeftHandIndex4")}`);
	assert.ok(worldY(rig, "RightHandIndex4") >= -0.001, `right fingertip went below floor: ${worldY(rig, "RightHandIndex4")}`);
	assert.ok(worldY(rig, "LeftToe_End") >= -0.001, `left toe went below floor: ${worldY(rig, "LeftToe_End")}`);
}

// 2. Lowering hips with bodyContact ON and footSnap ON keeps ankle planted AND toes/fingertips >= 0.
{
	const { rig, state, record, bodyDrag } = fresh();
	const hips = state.fkJoints.get("hips");
	const ankleBefore = worldY(rig, "LeftFoot");
	solveHandle({
		state, record, kind: "body", trackId: "hips",
		targetWorld: { worldDelta: new THREE.Vector3(0, -0.35, 0), startLocalPos: hips.bone.position.clone() },
		bodyContact: true, footSnap: true, bodyDrag,
	});
	assert.ok(Math.abs(worldY(rig, "LeftFoot") - ankleBefore) < 0.03, `planted ankle lifted too far: ${worldY(rig, "LeftFoot")}`);
	assert.ok(worldY(rig, "LeftToe_End") >= -0.001, `planted toe went below floor: ${worldY(rig, "LeftToe_End")}`);
	assert.ok(worldY(rig, "LeftHandIndex4") >= -0.001, `fingertip went below floor: ${worldY(rig, "LeftHandIndex4")}`);
}

// 3. Dragging a hand handle below the floor with bodyContact ON keeps its fingertips >= 0.
{
	const { rig, state, record, bodyDrag } = fresh();
	const hips = state.fkJoints.get("hips");
	// Crouch first so the shoulder is low enough that the hand can reach the floor.
	solveHandle({
		state, record, kind: "body", trackId: "hips",
		targetWorld: { worldDelta: new THREE.Vector3(0, -0.65, 0), startLocalPos: hips.bone.position.clone() },
		bodyContact: true, footSnap: false, bodyDrag,
	});
	solveHandle({
		state, record, kind: "chain", trackId: "leftHand",
		targetWorld: new THREE.Vector3(0.2, -0.5, 0),
		bodyContact: true, footSnap: false, bodyDrag,
	});
	assert.ok(worldY(rig, "LeftHandIndex4") >= -0.001, `dragged fingertip went below floor: ${worldY(rig, "LeftHandIndex4")}`);
}

// 4. Turning bodyContact OFF lets the hand/feet pass below the floor as requested.
{
	const { rig, state, record, bodyDrag } = fresh();
	const hips = state.fkJoints.get("hips");
	solveHandle({
		state, record, kind: "body", trackId: "hips",
		targetWorld: { worldDelta: new THREE.Vector3(0, -0.95, 0), startLocalPos: hips.bone.position.clone() },
		bodyContact: false, footSnap: false, bodyDrag,
	});
	assert.ok(worldY(rig, "LeftToe_End") < -0.5, "contact off still allows feet below the floor");
}

console.log("PASS ik floor contact keeps hand fingertips and foot toes above the floor");
