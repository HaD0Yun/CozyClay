#!/usr/bin/env node
// Facts of a motion in its draft and result (bin/agent/motion-sides.mjs): the world side of each object a body part meets
// and where that body's hips are from it, and the floor region each body crosses; every value computed again here from
// the clip by this test's own arithmetic. Bodies stand in the rest pose (hands at x = +-0.71..0.9 m, 1.44 m high).
import assert from "node:assert/strict";
import { fk, qAxisAngle, qRotate } from "../../src/lowvis/rig17.js";
import { contactsOf } from "../../src/lowvis/studio/contacts.js";
import { sideLine, sidesOf, travelsOf } from "../../bin/agent/motion-sides.mjs";
import { contactLines, rememberBoxes, sideLines, usedText } from "../../bin/agent/motion-fit.mjs";

const F = 24, REST = fk([0, 0, 0]);
const yawQ = deg => qAxisAngle([0, 1, 0], (deg * Math.PI) / 180);
function body(id, at, yaw = 0) {
	const pos = [], quat = [];
	for (let f = 0; f < F; f++) for (let j = 0; j < 17; j++) { const h = at(f), q = yawQ(yaw); pos.push(...qRotate(q, REST.pos[j]).map((v, k) => h[k] + v)); quat.push(...q); }
	return { id, pos, quat };
}
const prop = (id, size, centre, turn = 0) => ({ id, size, pos: [...centre], quat: qAxisAngle([0, 1, 0], (turn * Math.PI) / 180) });
const clipOf = (characters, props) => ({ frameCount: F, characters, props });
const still = v => () => v;
const sidesFor = (clip, pid) => sidesOf(clip, clip.props.find(p => p.id === pid), contactsOf(clip).get(pid));

// a block beside the right hand (the hand at x -0.71..-0.9): the hand meets its face toward +x of the world, whatever
// way the block is turned; the hips are 1.1 m toward +x of its middle
for (const turn of [0, 90, 180, 270, 37]) {
	const clip = clipOf([body("a", still([0, 1.043, 0]))], [prop("block", [0.4, 0.4, 0.4], [-1.1, 1.44, 0], turn)]);
	const sides = sidesFor(clip, "block");
	assert.ok(sides.length >= 1, `turn ${turn}: the hand meets it`);
	for (const s of sides) assert.deepEqual([s.who, s.part, s.sides, s.from], ["a", "right hand", ["+x"], ["+x"]], `turn ${turn}: ${JSON.stringify(s)}`);
	// by this test's arithmetic: the Hips joint at frame f, from the block's middle
	const f = contactsOf(clip).get("block")[0].frames[contactsOf(clip).get("block")[0].frames.length >> 1], hips = clip.characters[0].pos.slice((f * 17) * 3, (f * 17) * 3 + 3);
	assert.deepEqual(sides[0].m, [0, 0].map(() => Math.round(Math.hypot(hips[0] + 1.1, hips[2]) * 100) / 100));
}
console.log("PASS a face a hand meets is named by its world side whatever the object's turn; the hips' side and distance agree");

// an object tipped over: the side is the world's, not the object's own. A block 0.4 x 0.3 x 0.2 beside the hand, tipped
// 90 degrees about z: its own top looks toward -x and its own +x face up; the hand still meets what looks toward +x of
// the world. A plate under the hand turned upside down: the hand is on what is now its top.
{
	const tip = (axis, deg) => qAxisAngle(axis, (deg * Math.PI) / 180);
	const beside = clipOf([body("a", still([0, 1.043, 0]))], [{ id: "block", size: [0.4, 0.3, 0.2], pos: [-1.05, 1.44, 0], quat: tip([0, 0, 1], 90) }]);
	assert.deepEqual(sidesFor(beside, "block").map(s => s.sides), [["+x"]]);
	// the hips' distance is from the box's centre (1.05 m), not from the middle of its underside, which a tipped box is not over (0.9 m)
	assert.deepEqual(sidesFor(beside, "block").map(s => [s.from, s.m]), [[["+x"], [1.05, 1.05]]]);
	const plate = quat => clipOf([body("a", still([0, 1.043, 0]))], [{ id: "plate", size: [0.5, 0.02, 0.5], pos: [-0.8, 1.42, 0], quat }]);
	assert.deepEqual(sidesFor(plate(tip([1, 0, 0], 0)), "plate").map(s => s.sides), [["top"]]);
	assert.deepEqual(sidesFor(plate(tip([1, 0, 0], 180)), "plate").map(s => s.sides), [["top"]]);
	// a thin plate whose rim the hand meets from the side (the hand's middle 0.02 m past the rim, level with the plate): that face, not its top
	const rim = clipOf([body("a", still([0, 1.043, 0]))], [{ id: "plate", size: [0.3, 0.02, 0.3], pos: [-0.63, 1.44, 0], quat: [0, 0, 0, 1] }]);
	assert.deepEqual(sidesFor(rim, "plate").map(s => s.sides), [["-x"]]);
}
console.log("PASS a tipped object: the side named is the world's; a rim met from the side is that face");

// an object that turns under the hand through the row (a quarter turn about the world's up, the hand's place on it kept):
// every side the row meets is listed in the order it shows, and the hips' distance as its least and most
{
	// the hand's middle stays 0.22 m out on the box's own +x axis: the box goes round it as it turns
	const hand = [-0.805, 1.44, -0.07], centre = f => { const t = (f / (F - 1)) * Math.PI / 2; return [hand[0] - 0.22 * Math.cos(t), 1.44, hand[2] + 0.22 * Math.sin(t)]; };
	const pos = [], quat = [];
	for (let f = 0; f < F; f++) { pos.push(...centre(f)); quat.push(...qAxisAngle([0, 1, 0], (f / (F - 1)) * Math.PI / 2)); }
	const clip = clipOf([body("a", still([0, 1.043, 0]))], [{ id: "box", size: [0.4, 0.4, 0.4], pos, quat }]);
	const rows = sidesFor(clip, "box");
	assert.equal(rows.length, 1, JSON.stringify(rows));
	const [s] = rows;
	assert.deepEqual([s.sides, s.from, s.span], [["+x", "-z"], ["+x"], "f0-23"], JSON.stringify(s));
	const far = Array.from({ length: F }, (_, f) => Math.hypot(centre(f)[0], centre(f)[2])), r = v => Math.round(v * 100) / 100;
	assert.deepEqual(s.m, [r(Math.min(...far)), r(Math.max(...far))]);
	assert.equal(sideLine("box (cube-2)", [s]), `box (cube-2), world sides met: a right hand +x face then -z face, hips +x ${s.m[0]}-${s.m[1]} m f0-23`);
}
console.log("PASS an object that turns through a row: each side and direction in the order it shows, the distance as a range");

// a table under the right hand: top; a body turned 90 degrees: its right hand is now toward +z (rest right hand at -x, turned +90 about y)
{
	const top = sidesFor(clipOf([body("a", still([0, 1.043, 0]))], [prop("table", [0.6, 0.4, 0.6], [-0.8, 1.23, 0])]), "table");
	assert.deepEqual(top.map(s => [s.part, s.sides, s.from]), [["right hand", ["top"], ["+x"]]]);
	const turned = clipOf([body("a", still([0, 1.043, 0]), 90)], [prop("block", [0.4, 0.4, 0.4], [0, 1.44, 1.1])]);
	assert.deepEqual(sidesFor(turned, "block").map(s => [s.part, s.sides, s.from]), [["right hand", ["-z"], ["-z"]]]);
	assert.match(sideLine("block (cube-1)", sidesFor(turned, "block")), /^block \(cube-1\), world sides met: a right hand -z face, hips -z 1\.1 m f0-23$/);
}
console.log("PASS top, and a turned body: the side follows the world, not the body");

// the floor region per body, by this test's arithmetic over every joint and frame
{
	const walk = body("w", f => [f * 0.05, 1.043, 0.3]), stand = body("s", still([2, 1.043, -1]));
	const got = travelsOf(clipOf([walk, stand], []));
	for (const [k, b] of [walk, stand].entries()) {
		const xs = [], zs = [];
		for (let i = 0; i < b.pos.length; i += 3) { xs.push(b.pos[i]); zs.push(b.pos[i + 2]); }
		const r = v => Math.round(v * 100) / 100;
		assert.deepEqual(got[k], { id: b.id, x: [r(Math.min(...xs)), r(Math.max(...xs))], z: [r(Math.min(...zs)), r(Math.max(...zs))] });
	}
	assert.equal(usedText(new Map(), got), `The bodies cross the floor: w within x ${got[0].x.join(" to ")}, z ${got[0].z.join(" to ")}; s within x ${got[1].x.join(" to ")}, z ${got[1].z.join(" to ")}.`);
}
console.log("PASS each body's floor region equals the min and max of its joints over the clip");

// sizes: what the agent reads of a motion whose one body meets one object, in scenes of 5, 20 and 50 props (the others
// untouched): the sides lines grow with the objects met, not with the scene
{
	const sizes = [];
	for (const n of [5, 20, 50]) {
		const props = [prop("table", [0.6, 0.4, 0.6], [-0.8, 1.23, 0]), ...Array.from({ length: n - 1 }, (_, k) => prop(`p${k}`, [0.3, 0.3, 0.3], [3 + (k % 10), 0.15, 3 + Math.floor(k / 10)]))];
		const clip = clipOf([body("a", still([0, 1.043, 0]))], props), placed = Object.fromEntries(props.map((p, k) => [p.id, `obj-${k}`]));
		const scene = { characters: [{ id: "a", at: [0, 0] }], props: props.map(p => ({ id: p.id, size: p.size, at: p.pos })) };
		// the clip's contacts are read with the engine's aux; without a spec they come from geometry alone (contacts.js)
		rememberBoxes(`k${n}`, scene, placed, [], { clip, spec: null });
		const sides = sideLines(`k${n}`), contacts = contactLines(`k${n}`);
		sizes.push({ props: n, sides: JSON.stringify(sides).length, contacts: JSON.stringify(contacts).length });
	}
	assert.ok(sizes.every(s => s.sides === sizes[0].sides), JSON.stringify(sizes));
	console.log(`PASS sizes ${JSON.stringify(sizes)}`);
}

// through the real door, runMotion, studioScene and installClip with a scripted writer (studio-draft-harness.mjs): a
// compiled motion whose left hand takes a crate off a bench answers the lines in its draft and, with the install's fit
// (motion-door.mjs turnMotionDoor), in its installed result; a motion whose body meets nothing answers no such field
{
	const { scriptedWriter, studioEditor, turn, written } = await import("./studio-draft-harness.mjs");
	const { installFit } = await import("../../bin/agent/motion-fit.mjs");
	const set = { frames: 48, characters: [{ id: "a1", at: [0, 0.1], heading: 0 }], props: [{ id: "bench", size: [1, 0.75, 0.6], at: [0, 0.375, 0.75] }, { id: "crate", size: [0.3, 0.2, 0.3], at: [0.1, 0.85, 0.7], moves: true }] };
	const run = async (key, spec) => {
		const studio = studioEditor(), writer = scriptedWriter([written(set, spec)]), t = turn({ studio, writer, key });
		await t.call;
		const early = t.result();
		await writer.step();
		const draft = await early;
		await writer.step();
		const done = await t.result();
		assert.equal(done.installed, true, JSON.stringify(done));
		return { draft, fit: await installFit(key, studio.hub, 0) };
	};
	const held = await run("sides-held", { a1: [[0, "idle"], [8, "hold", { prop: "crate", hand: "L", at: [0, 0.12, -0.04], over: 12 }]] });
	assert.ok(held.draft.sides?.length >= 1, JSON.stringify(held.draft));
	for (const line of held.draft.sides) assert.match(line, /^(crate|bench) \([^)]+\), world sides met: a1 (left|right) hand /);
	assert.deepEqual(held.draft.sides, sideLines("sides-held"), "the draft answers the conversation's lines");
	assert.deepEqual(held.fit.sides, held.draft.sides, "the installed result's fit answers the same lines");
	assert.equal(held.draft.sides.length, held.draft.contacts.length, "one line per object a body meets, as contacts has");
	const idle = await run("sides-idle", { a1: [[0, "idle"]] });
	assert.equal("sides" in idle.draft, false);
	assert.equal("sides" in idle.fit, false);
	console.log(`PASS the door: ${held.draft.sides.length} line(s) in the draft and in the installed fit of a motion that takes a crate; none for a body that meets nothing`);
}
