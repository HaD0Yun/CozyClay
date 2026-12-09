// Auto Pose handle state without a browser: start state, switching on and off, tolerance clamps, press, drag,
// held places and kept turns. Pure data; the solver and the pose operations run on cc-pose.
import assert from "node:assert/strict";
import { test } from "node:test";
import { axisAngle } from "../../src/poser/mat3.js";
import { afterDrag, canMove, canTurn, forgetLeft, heldPlace, initialHandles, pressHandles, setEnabled, setHoldsRotation, setHeld, setTolerance } from "../../src/poser/ui/handle-state.js";

const I9 = [1, 0, 0, 0, 1, 0, 0, 0, 1];
const rot = (x, y, z, t) => Array.from(axisAngle(new Float64Array(9), 0, x, y, z, t));
const press = (state) => pressHandles(state, { jointAt: (j) => [j / 100, 1, 0], turnAt: () => I9, lookHome: [0, 1.6, 0.45] });

test("start state: the six core handles on, feet and toes held, default tolerance", () => {
	const s = initialHandles();
	assert.equal(Object.keys(s).length, 19, "every handle but the whole-body mover");
	assert.deepEqual(Object.keys(s).filter((id) => s[id].enabled).sort(), ["hips", "leftFoot", "leftHand", "lookAt", "rightFoot", "rightHand"]);
	assert.deepEqual(Object.keys(s).filter((id) => s[id].held).sort(), ["leftFoot", "leftToes", "rightFoot", "rightToes"]);
	assert.ok(Object.values(s).every((h) => h.tolerance === 0.005 && !h.holdsRotation && !h.placed));
	assert.equal(canMove("spineLow"), false);
	assert.equal(canTurn("spineLow"), true);
	assert.equal(canMove("lookAt"), true);
});

test("switching on does not re-solve, switching off does; tolerance is clamped", () => {
	let s = initialHandles();
	const on = setEnabled(s, "leftElbow", true);
	assert.equal(on.resolve, false);
	assert.equal(on.state.leftElbow.enabled, true);
	const off = setEnabled(on.state, "leftElbow", false);
	assert.equal(off.resolve, true);
	assert.equal(setEnabled(s, "leftElbow", false).resolve, false, "already off: nothing to do");
	s = setTolerance(s, "leftHand", 9);
	assert.equal(s.leftHand.tolerance, 0.5);
	s = setTolerance(s, "leftHand", 0, { rotation: true });
	assert.equal(s.leftHand.rotTolerance, 0.001);
});

test("press reads places and turns from the pose; places and turns the user left stay until stale", () => {
	let s = press(initialHandles());
	assert.deepEqual(s.leftHand.place, [0.13, 1, 0]);
	assert.deepEqual(s.lookAt.place, [0, 1.6, 0.45], "an unplaced look-at sits in front of the head");
	s = afterDrag(s, { id: "rightHand", target: [-0.4, 1.3, 0.3], pressTurn: I9 });
	assert.equal(s.rightHand.held, true, "a dragged handle stays held (sticky)");
	assert.equal(s.rightHand.left, true);
	assert.deepEqual(heldPlace(s, "rightHand"), [-0.4, 1.3, 0.3]);
	assert.equal(heldPlace(s, "leftHand"), null, "a following handle sits on its joint");
	s = press(s);
	assert.deepEqual(s.rightHand.place, [-0.4, 1.3, 0.3], "the next press keeps the place the user left");
	s = press(forgetLeft(s));
	assert.deepEqual(s.rightHand.place, [0.19, 1, 0], "after an outside change it reads the joint again");
	assert.equal(s.rightHand.held, true, "it stays held");
	s = setHeld(afterDrag(s, { id: "rightHand", target: [0, 1, 0] }), "rightHand", false);
	assert.equal(s.rightHand.left, false, "unpinning lets it follow the body again");
});

test("dragging a switched-off guide turns it on; a real turn holds the rotation; a dragged look target stays put", () => {
	let s = afterDrag(press(initialHandles()), { id: "leftKnee", target: [0.1, 0.5, 0.2] });
	assert.equal(s.leftKnee.enabled, true);
	s = afterDrag(s, { id: "leftHand", turn: rot(0, 1, 0, (1 * Math.PI) / 180), pressTurn: I9 });
	assert.equal(s.leftHand.holdsRotation, false, "1 degree does not keep the turn");
	const turn = rot(0, 1, 0, (3 * Math.PI) / 180);
	s = afterDrag(s, { id: "leftHand", turn, pressTurn: I9 });
	assert.equal(s.leftHand.holdsRotation, true, "3 degrees keeps it");
	assert.deepEqual(press(s).leftHand.turn, turn, "the kept turn survives the next press");
	assert.equal(setHoldsRotation(s, "leftHand", false).leftHand.turnSet, false);
	s = afterDrag(s, { id: "lookAt", target: [0.3, 1.5, 1] });
	assert.equal(s.lookAt.placed, true);
	assert.deepEqual(heldPlace(s, "lookAt"), [0.3, 1.5, 1]);
	assert.deepEqual(forgetLeft(s).lookAt.place, [0.3, 1.5, 1], "a placed look-at is a world point and stays");
});
