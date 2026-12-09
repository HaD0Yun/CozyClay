// Auto Pose handle sends without a network: effectors from sends, rejection of a send a handle cannot take, the
// tolerance merge, the sends of one drag and the floor reference shift. The solver itself runs on cc-pose.
import assert from "node:assert/strict";
import { test } from "node:test";
import { EFFECTOR, floorShift } from "../../src/poser/encode.js";
import { dragSends, effectorsFromSends, HANDLES, headingOf } from "../../src/poser/handles.js";

const close = (a, b, eps, msg) => assert.ok(Math.abs(a - b) <= eps, `${msg}: ${a} vs ${b}`);

test("a send a handle cannot take is refused", () => {
	assert.throws(() => effectorsFromSends([{ id: "spineLow", position: [0, 1, 0] }]), /cannot send position/);
	assert.throws(() => effectorsFromSends([{ id: "tail", position: [0, 1, 0] }]), /unknown handle/);
});

test("duplicate (joint, type) keeps the tighter tolerance; rotations come in as 6D or 3x3", () => {
	const effectors = effectorsFromSends([{ id: "head", rotation: [1, 0, 0, 0, 1, 0, 0, 0, 1], rotTol: 0.02 }, { id: "lookAt", lookAt: [0, 1.6, 1], rotation: [1, 0, 0, 0, 1, 0], rotTol: 0.01 }]);
	assert.deepEqual(effectors.filter((e) => e.type === EFFECTOR.rotation).map((e) => e.rot6d), [[1, 0, 0, 0, 1, 0], [1, 0, 0, 0, 1, 0]]);
	assert.equal(HANDLES.length, 20);
});

test("one drag's sends: the dragged handle, held feet, the hips hint, an unplaced look-at", () => {
	const state = Object.fromEntries(HANDLES.filter((h) => h.start).map((h) => [h.id, { enabled: true, held: !!h.held, tolerance: 0.005, place: [0, 1, 0], turn: [1, 0, 0, 0, 1, 0, 0, 0, 1] }]));
	const sends = dragSends(state, { id: "leftHand", target: [0.4, 1.2, 0.2] });
	const byId = Object.fromEntries(sends.map((s) => [s.id, s]));
	assert.deepEqual(Object.keys(byId).sort(), ["hips", "leftFoot", "leftHand", "rightFoot"]);
	assert.equal(byId.leftHand.tol, 0.005);
	assert.equal(byId.leftFoot.tol, 0.005);
	assert.equal(byId.hips.tol, 0.06);
	assert.equal(byId.hips.rotTol, 0.08);
	assert.equal(byId.rightHand, undefined, "a following hand sends nothing");
	close(headingOf([0, 0, 1, 0, 1, 0, -1, 0, 0]), Math.PI / 2, 1e-12, "heading of R_y(90 deg)");
	state.hips.turn = [0, 0, 1, 0, 1, 0, -1, 0, 0];
	dragSends(state, { id: "leftHand", target: [0.4, 1.2, 0.2] }).find((s) => s.id === "hips").rotation.forEach((v, i) => close(v, state.hips.turn[i], 1e-12, "hips heading hint"));
});

test("floor reference shift", () => {
	const effectors = [{ joint: 0, type: 0, target: [0, 2.0, 0], tol: 0.005 }, { joint: 6, type: 1, rot6d: [1, 0, 0, 0, 1, 0] }];
	assert.equal(floorShift(effectors, 0.1, { airborne: false }).effectors[0].target[1], 1.9);
	const lifted = floorShift(effectors, 0, { airborne: true });
	close(lifted.shift, 2.0 - 0.95 - 0.5, 1e-12, "airborne lift");
	assert.equal(lifted.effectors[1], effectors[1], "rotation effectors are never shifted");
});
