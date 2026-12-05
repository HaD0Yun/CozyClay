#!/usr/bin/env node
import "./lowvis/block-figure.mjs"; // the rig's own body: scale 1 of the block figure (figure.js: the launch names the look)
import assert from "node:assert/strict";
import { placementAt, resolveCharacterPlacement, sampleRootPath } from "../src/root-path.js";
import { characterGizmoView } from "../src/stage-gizmo.js";

const character = {
	id: "proxy",
	x: 0,
	z: 0,
	rot: 12,
	posture: "stand",
	pose: null,
	layer: { waypoints: [
		{ id: "one", frame: 24, x: 2, z: 0, heading: null },
		{ id: "two", frame: 48, x: 2, z: 2, heading: null },
	] },
};
const near = (actual, expected) => assert.ok(Math.abs(actual - expected) < 1e-9, `${actual} != ${expected}`);
near(sampleRootPath(character, 0).x, 0);
near(sampleRootPath(character, 12).x, 1);
near(sampleRootPath(character, 12).z, 0);
near(sampleRootPath(character, 36).x, 2);
near(sampleRootPath(character, 36).z, 1);
near(sampleRootPath(character, 100).x, 2);
near(sampleRootPath(character, 100).z, 2);
near(sampleRootPath(character, 12).heading, 90);
near(sampleRootPath(character, 36).heading, 0);
near(sampleRootPath({ ...character, layer: { waypoints: [{ frame: 24, x: 2, z: 0, heading: 90 }] } }, 12).heading, 90);
assert.equal(sampleRootPath({ ...character, layer: { waypoints: [] } }, 12), null);

const placementCharacter = { ...character, x: 1, z: 1, rot: 10, posture: "sit", pose: { name: "base" }, layer: { waypoints: [] } };
assert.deepEqual(resolveCharacterPlacement(placementCharacter, 12), { x: 1, z: 1, rot: 10, posture: "sit", pose: { name: "base" } });
const shotAt = frame => {
	assert.equal(frame, 12);
	return { cast: { proxy: { x: 4, z: 5, rot: 33 } } };
};
const pathCharacter = { ...placementCharacter, layer: character.layer };
assert.equal(resolveCharacterPlacement(pathCharacter, 12, { shotAt }).x, 1.5);
assert.deepEqual(resolveCharacterPlacement(pathCharacter, 12, { shotAt, takeRoot: { x: 8, z: 9, rot: 77 } }),
	{ x: 8, z: 9, rot: 77, posture: "sit", pose: { name: "base" } });
assert.deepEqual(resolveCharacterPlacement({ ...placementCharacter, layer: { waypoints: [] } }, 12, {
	shotAt: () => ({ cast: { proxy: { x: 4, z: 5, rot: 33, posture: "lie", pose: { name: "shot" } } } }),
}), { x: 1, z: 1, rot: 10, posture: "sit", pose: { name: "base" } }, "an old shot's per-shot cast override no longer places a character");
assert.deepEqual(sampleRootPath(character, -10), { x: 0, z: 0, heading: 12, posture: "stand", y: 0 });
assert.deepEqual(sampleRootPath(character, 12, { fps: 48 }), sampleRootPath(character, 12));
const stationary = { ...character, layer: { waypoints: [{ frame: 24, x: 0, z: 0, heading: null }] } };
assert.equal(sampleRootPath(stationary, 12).heading, 12);
const rigged = { ...pathCharacter, model: "y-bot-tpose" };
assert.deepEqual(placementAt(rigged, 12, {
	shotAt: () => ({ kind: "clip", cast: { proxy: { x: 4, z: 5, rot: 33 } } }),
}), rigged);
assert.deepEqual(placementAt(rigged, 12, {
	shotAt: () => ({ kind: "still", cast: { proxy: { x: 4, z: 5, rot: 33 } } }),
}), rigged, "an old still's per-shot cast override no longer moves a character");
assert.equal(placementAt({ ...pathCharacter, model: "proxy-figure" }, 12, {
	shotAt: () => ({ kind: "clip", cast: { proxy: { x: 4, z: 5, rot: 33 } } }),
}).x, 1.5);
console.log("PASS root path interpolation, heading, hold, null, and placement priority");

// The selected character's gizmo (stage-gizmo.js): with a take it stands at the take's body (the hips across the
// floor, turned with the character) at the playhead, and `offset` maps a drag back to the character's own place.
const walker = { id: "walker", model: "x-bot-tpose", x: 1, z: 2, rot: 90, scale: 1 };
const hips = new Float32Array(3 * 3); hips.set([0, 1, 0, 0, 1, 1.5, 0.5, 1, 3]); // frame 0 at the start, then 1.5 m and 3 m ahead
const take = { frames: 3, hips };
const view = frame => characterGizmoView({ selected: true, characters: [walker], activeCharacterId: "walker", activeCharacter: walker, motion: take, shots: [], activeId: "walker", frame });
const nearAll = (a, b) => a.every((v, i) => Math.abs(v - b[i]) < 1e-6);
assert.ok(nearAll(view(0).position, [1, 0, 2]), "frame 0: the gizmo is at the take's start");
assert.ok(nearAll(view(1).position, [2.5, 0, 2]), `frame 1: 1.5 m ahead, turned 90 degrees to +X (${view(1).position})`);
assert.ok(nearAll(view(2).position, [4, 0, 1.5]), `frame 2: at the body, not at the start (${view(2).position})`);
assert.ok(nearAll(view(2).offset, [3, -0.5]), "the offset is the body's distance from the character's place");
const dragged = { x: view(2).position[0] + 0.25, z: view(2).position[2] };
assert.ok(nearAll([dragged.x - view(2).offset[0], dragged.z - view(2).offset[1]], [1.25, 2]), "a 0.25 m drag moves the character (the whole take) by 0.25 m");
const still = { ...walker, id: "still" };
assert.ok(nearAll(characterGizmoView({ selected: true, characters: [still], activeCharacterId: "still", activeCharacter: still, motion: null, shots: [], activeId: "still", frame: 2 }).position, [1, 0, 2]), "without a take the gizmo stays on the character");
console.log("PASS the character gizmo follows a take's body at the playhead");

// Pin transitions (box previs): a pin's posture, height and heading are reached AT its frame, eased over the
// PIN_TRANSITION_SECONDS before it (never before the pin before it); one rule for every posture. Heights are compared
// as the hips' height (proxyHipLift), the one point all three postures share; the shape switches at the span's middle.
{
	const { PIN_TRANSITION_SECONDS } = await import("../src/root-path.js");
	const { proxyHipLift } = await import("../src/proxy-figure-shape.js");
	const span = PIN_TRANSITION_SECONDS * 24;
	assert.equal(span, 12, "half a second is 12 frames at 24 fps");
	const at = (entry, frame) => sampleRootPath(entry, frame);
	const hips = s => s.y + proxyHipLift(s.posture), STAND = proxyHipLift("stand"), LIE = proxyHipLift("lie");
	// stand -> sit in place, turning from 0 to 90 to sit (a seat to the side)
	const sitDown = { x: 0, z: 0, rot: 0, posture: "stand", layer: { waypoints: [{ frame: 24, x: 0, z: 0, posture: "sit", y: 0.49, heading: 90 }] } };
	for (const frame of [1, 11, 12]) {
		const s = at(sitDown, frame);
		assert.equal(s.posture, "stand"); near(s.y, 0); near(s.heading, 0);
	}
	assert.equal(at(sitDown, 17).posture, "stand", "the shape switches at the span's middle, not before");
	assert.equal(at(sitDown, 18).posture, "sit", "frame 18 is the middle of 12..24");
	near(at(sitDown, 18).heading, 45);
	near(hips(at(sitDown, 18)), (STAND + 0.49) / 2);
	near(at(sitDown, 18).y, (STAND + 0.49) / 2);
	near(hips(at(sitDown, 17)), STAND + (0.49 - STAND) * (25 / 144) * (3 - 10 / 12));
	near(at(sitDown, 24).y, 0.49); near(at(sitDown, 24).heading, 90); assert.equal(at(sitDown, 24).posture, "sit");
	near(at(sitDown, 40).y, 0.49); near(at(sitDown, 40).heading, 90);
	// the hips' height moves without a jump across the switch: no step from frame to frame is above the eased curve's steepest (1.5 x the even step)
	let last = hips(at(sitDown, 0));
	for (let frame = 1; frame <= 30; frame++) { const now = hips(at(sitDown, frame)); assert.ok(Math.abs(now - last) < 1.6 * Math.abs(STAND - 0.49) / 12, `frame ${frame}`); last = now; }
	// sit -> stand 4 frames later: the change starts at the earlier pin, not 12 frames back
	const quick = { ...sitDown, layer: { waypoints: [...sitDown.layer.waypoints, { frame: 28, x: 0, z: 0, posture: "stand", y: 0, heading: 90 }] } };
	assert.equal(at(quick, 24).posture, "sit"); near(at(quick, 24).y, 0.49);
	assert.equal(at(quick, 25).posture, "sit"); assert.equal(at(quick, 26).posture, "stand");
	near(hips(at(quick, 26)), (0.49 + STAND) / 2); near(at(quick, 28).y, 0); assert.equal(at(quick, 28).posture, "stand");
	// lie on a bed from standing beside it: the same rule, the hips half the box's depth over the surface
	const lieDown = { x: 0, z: 0, rot: 0, posture: "stand", layer: { waypoints: [{ frame: 48, x: 0, z: 0, posture: "lie", y: 0.55, heading: 180 }] } };
	assert.equal(at(lieDown, 41).posture, "stand"); assert.equal(at(lieDown, 42).posture, "lie");
	near(hips(at(lieDown, 42)), (STAND + 0.55 + LIE) / 2);
	near(at(lieDown, 48).y, 0.55); near(at(lieDown, 36).heading, 0); near(Math.abs(at(lieDown, 42).heading), 90, "a half turn goes either way");
	// walking in, then sitting: faces the way it walks, turns into it after a pin and to the pin's heading before the next
	const walkSit = { x: 0, z: 0, rot: 0, layer: { waypoints: [{ frame: 24, x: 0, z: 2 }, { frame: 48, x: 1, z: 2, posture: "sit", y: 0.48, heading: 0 }] } };
	near(at(walkSit, 12).heading, 0);
	near(at(walkSit, 30).heading, 45, "6 of 12 frames into the leg: half way into the new travel direction");
	near(at(walkSit, 36).heading, 90); near(at(walkSit, 42).heading, 45); near(at(walkSit, 48).heading, 0);
	assert.equal(at(walkSit, 41).posture, "stand"); assert.equal(at(walkSit, 42).posture, "sit");
	near(at(walkSit, 30).y, 0, "posture held: no height change before the span");
	// a moving leg that keeps its posture carries its height with x and z (steps)
	const steps = { x: 0, z: 0, rot: 0, posture: "stand", layer: { waypoints: [{ frame: 24, x: 0, z: 2, y: 0.51 }] } };
	near(at(steps, 12).y, 0.255); assert.equal(at(steps, 12).posture, "stand");
	// turning the short way round across 180
	const around = { x: 0, z: 0, rot: 170, layer: { waypoints: [{ frame: 24, x: 0, z: 0, heading: -170 }] } };
	near(at(around, 18).heading, 180); near(at(around, 24).heading, -170);
	// the stage and the export read the same sampler (placementAt): its rot, y and posture
	const placed = placementAt({ ...sitDown, model: "proxy-figure" }, 18);
	assert.deepEqual([placed.rot, placed.y, placed.posture], [at(sitDown, 18).heading, at(sitDown, 18).y, at(sitDown, 18).posture]);
	console.log("PASS pin transitions: heading, posture and height eased over the 12 frames before a pin, shape switched at the middle, never before the previous pin");
}
