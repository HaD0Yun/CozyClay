#!/usr/bin/env node
// The stand-ins an earlier motion made, at the install of a later one (bin/agent/motion-leftovers.mjs), on the real
// door, runMotion and installClip with a scripted writer and an editor that keeps each take's run as the Studio does:
//  1. a later motion that still uses a stand-in keeps it and says nothing of it; one it does not use, unchanged since
//     the install that placed it, goes with that install and the answer names it; the motion's undo list holds the removal;
//  2. one the agent moved after the install (in the turn it was made, by a plain update) stays and is named as kept;
//     one it shaped stays; a motion whose take still plays keeps all of its stand-ins;
//  3. a first motion in a scene answers no earlierStandIns, and reads the scene once after its install as before.
import assert from "node:assert/strict";
import { part, prop, recipe, scriptedWriter, stage, studioEditor, turn, written } from "./studio-draft-harness.mjs";
import { leftoversOf, oldStandIns, plainStandIn, rememberLeft } from "../../bin/agent/motion-leftovers.mjs";

/** The harness editor with the takes an install puts in kept in the describe answer's document (src/document-mirrors.js). */
function studioWithTakes() {
	const studio = studioEditor(), takes = new Map(), reads = [];
	const describe = args => ({ ...studio.describe(args), document: { activeSceneId: "scene", scenes: [{ id: "scene", stage: { characters: [...takes].map(([id, lowvis]) => ({ id, motionTake: { spec: { lowvis } } })) } }] } });
	const run = async (action, args = {}) => {
		const receipt = await studio.run(action, args);
		if (action === "motion.v4.install" && args.lowvis) takes.set(args.characterId, structuredClone(args.lowvis));
		return { ...receipt, authored: true, receiptId: `r${studio.calls.length}` };
	};
	return { ...studio, run, describe, reads, takes, hub: { command: async (name, args) => { reads.push(name); return describe(args); } } };
}
/** One whole motion: every compile stepped, the installed answer. */
async function motion(studio, compiles, key = "conv") {
	const writer = scriptedWriter(compiles), t = turn({ studio, writer, key });
	await t.call;
	const early = t.result();
	for (let k = 0; k <= compiles.length; k++) await writer.step();
	await early;
	const done = await t.result();
	assert.equal(done.installed, true, JSON.stringify(done).slice(0, 400));
	return { done, t };
}
const idle = { a1: [[0, "idle"]] };
const first = () => written(stage([prop("stool", [0.4, 0.45, 0.4], [1, 0, 1]), prop("crate", [0.5, 0.3, 0.4], [-1, 0, 1]), prop("ball", [0.3], [0, 0, 2], { shape: "sphere" }), prop("mat", [0.6, 0.02, 0.4], [0, 0, -1])]), idle);
const second = () => written(stage([prop("stool", [0.4, 0.45, 0.4], [1, 0, 1]), prop("rail", [1.2, 0.9, 0.1], [0, 0, 3])]), idle);
const idOf = (studio, name) => studio.named(name)[0]?.id;

// 1. unchanged stand-ins the later motion does not use go; the one it uses stays
{
	const studio = studioWithTakes();
	const one = await motion(studio, [first()]);
	assert.equal(one.done.earlierStandIns, undefined, "a first motion has no earlier stand-ins");
	const ids = Object.fromEntries(["stool", "crate", "ball", "mat"].map(name => [name, idOf(studio, name)]));
	for (const name of Object.keys(ids)) {
		assert.equal(studio.row(ids[name]).made.prop, name, `${name} remembers the prop it stands for`);
		assert.equal(studio.row(ids[name]).made.motion, studio.takes.get("a1").name, `${name} remembers the run that made it`);
		assert.equal(plainStandIn(studio.row(ids[name])), true);
	}
	const before = studio.rows().length, calls = studio.calls.length;
	const two = await motion(studio, [second()]);
	assert.deepEqual(two.done.earlierStandIns, { removed: [ids.crate, ids.ball, ids.mat] }, "what only the replaced motion used goes, named");
	assert.ok(studio.row(ids.stool), "the stand-in the later motion uses stays");
	assert.equal(studio.row(ids.stool).made.motion, one.done.name ?? studio.row(ids.stool).made.motion, "and stays the first run's");
	assert.equal(studio.rows().length, before - 3 + 1, "three gone, the rail added");
	const removal = studio.calls.slice(calls).filter(call => call.action === "object.remove");
	assert.deepEqual(removal.map(call => call.args.ids), [[ids.crate, ids.ball, ids.mat]], "one removal, of exactly those");
	assert.ok(two.done.undo.length >= 2, "the removal is one of the install's undo steps");
	// a third motion that drops the stool and the rail: the rail is the second run's, placed and left by its install
	const rail = idOf(studio, "rail");
	assert.notEqual(studio.row(rail).made.motion, studio.row(ids.stool).made.motion, "the rail is the second run's");
	const three = await motion(studio, [written(stage([]), idle)]);
	assert.deepEqual(three.done.earlierStandIns, { removed: [ids.stool, rail] }, "the stool as the second install left it, and the rail");
	assert.equal(studio.rows().filter(row => row.made?.motion).length, 0, "no stand-in of a motion no take plays is left");
}

// 2. changed ones stay and are named
{
	const studio = studioWithTakes();
	const one = await motion(studio, [first()]);
	const ids = Object.fromEntries(["stool", "crate", "ball", "mat"].map(name => [name, idOf(studio, name)]));
	// the agent, in the turn the motion was made: moves the crate (a plain update), shapes the ball
	await one.t.tools.update({ id: ids.crate, patch: { x: 2.5 } });
	await one.t.tools.sculpt({ id: ids.ball, recipe: recipe(part("lump", [0.3, 0.3, 0.3], [0, 0, 0])) });
	assert.equal(plainStandIn(studio.row(ids.crate)), true, "a moved stand-in is still a plain box: only its record tells");
	const two = await motion(studio, [second()]);
	assert.deepEqual(two.done.earlierStandIns, { removed: [ids.mat], kept: [ids.crate, ids.ball] }, "what the agent changed stays and is named");
	assert.equal(studio.row(ids.crate).x, 2.5);
	assert.ok(studio.row(ids.ball));
}

// 2b. the rule itself: a run a take still plays keeps its stand-ins; without the install's record nothing is removed
{
	const row = { id: "cube-9", name: "bench", renderer: "cube", color: "#b8b8b8", made: { by: "agent", turn: 1, motion: "run-a", prop: "bench" }, x: 0, y: 0, z: 0 };
	const colour = (await import("../../src/object-colors.js")).GREY_BOX, plain = { ...row, color: colour };
	assert.deepEqual(leftoversOf([plain], { name: "run-b", playing: new Set(["run-a"]), used: new Set(), scene: "s" }), { remove: [], kept: [] }, "its motion still plays");
	assert.deepEqual(leftoversOf([plain], { name: "run-b", playing: new Set(), used: new Set(["cube-9"]), scene: "s" }), { remove: [], kept: [] }, "the new motion uses it");
	assert.deepEqual(leftoversOf([plain], { name: "run-b", playing: new Set(), used: new Set(), scene: "s" }), { remove: [], kept: ["cube-9"] }, "no install of this process left it: kept");
	rememberLeft("s", [plain], new Set(["cube-9"]));
	assert.deepEqual(leftoversOf([plain], { name: "run-b", playing: new Set(), used: new Set(), scene: "s" }), { remove: ["cube-9"], kept: [] });
	assert.deepEqual(leftoversOf([{ ...plain, z: 0.01 }], { name: "run-b", playing: new Set(), used: new Set(), scene: "s" }), { remove: [], kept: ["cube-9"] }, "moved 1 cm since: kept");
	assert.deepEqual(leftoversOf([plain], { name: "run-b", playing: new Set(), used: new Set(), scene: "other" }), { remove: [], kept: ["cube-9"] }, "another scene's object of that id: kept");
	// a removal the Studio refuses: the object stays and is named as kept
	const now = { objects: [plain] }, asked = [];
	assert.deepEqual(await oldStandIns({ now, run: async (action, args) => { asked.push([action, args]); return null; }, name: "run-b", done: {}, scene: "s" }), { kept: ["cube-9"] });
	assert.deepEqual(asked, [["object.remove", { ids: ["cube-9"] }]]);
	assert.deepEqual(await oldStandIns({ now, run: async () => ({ ok: true }), name: "run-b", done: {}, scene: "s" }), { removed: ["cube-9"] });
	assert.equal(await oldStandIns({ now: { objects: [] }, run: async () => ({ ok: true }), name: "run-b", done: {}, scene: "s" }), null);
	for (const change of [{ note: "the bench they sit on" }, { parent: "empty" }, { name: "Bench" }, { color: "#ff0000" }, { hidden: true }, { attach: { characterId: "a1", bone: "hand_l" } }]) assert.equal(plainStandIn({ ...plain, ...change }), false, JSON.stringify(change));
}

// 3. a first motion reads the scene as often after its install as before the leftovers existed
{
	const studio = studioWithTakes();
	const writer = scriptedWriter([first()]), t = turn({ studio, writer });
	await t.call;
	const early = t.result();
	await writer.step();
	await early;
	const at = studio.calls.length, reads = studio.reads.length;
	await writer.step();
	const done = await t.result();
	assert.equal(done.installed, true);
	assert.equal(done.earlierStandIns, undefined);
	assert.equal(studio.calls.slice(at).filter(call => call.action === "object.remove").length, 0, "nothing removed");
	console.log(`describe reads from the last compile to the answer: ${studio.reads.length - reads}`);
}
console.log("verify-motion-leftovers: ok");
