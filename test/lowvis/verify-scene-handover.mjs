#!/usr/bin/env node
// The scene the motion writer is handed (src/lowvis/studio/scene.js, scene-pick.js; bin/agent/motion-run.mjs,
// motion-since.mjs), on scenes made up for this test:
// - past the count, what the request names (by its Studio id, by the id the writer was told, by its name) and what the
//   motion that plays holds are given whole whatever the count, then what stands nearest a character; the rest is told
//   to the writer by id and to the Studio agent as a count; an id is the same whatever the request names; a scene
//   within the count is as before;
// - the take keeps the Studio object each prop is (ties) and the objects the writer was given: a renamed stand-in and a
//   name another object shares still join the take's object, and an id the Studio gives again to an object of another
//   size does not;
// - a follow-up's tool holds the last scene as the Studio has it now, and the writer is told what moved, is new, is gone;
//   nothing that stands is told gone;
// - a prop the writer makes under the id of an object it was not given is said to the caller.
import "./block-figure.mjs";
import assert from "node:assert/strict";
import { studioScene } from "../../src/lowvis/studio/scene.js";
import { installClip, addStandIn, standInOf } from "../../src/lowvis/studio/install.js";
import { toldRead } from "../../bin/agent/motion-engine.mjs";
// the shapes a kept scene carries, as the motion run reads them (the kernel's told.sceneShapes)
const sceneShapes = async scene => (await toldRead("told.sceneShapes", { scene: scene ?? null })).shapes;
import { runMotion } from "../../bin/agent/motion-run.mjs";
import { studioEditor, written, prop, recipe, part } from "./studio-draft-harness.mjs";

const ON = { turn: true, tops: true, body: true, kinds: true };
const crate = (n, x, z, name = `Crate ${n}`) => ({ id: `cube-${n}`, name, renderer: "cube", x, y: 0, z, rot: 0, footprint: { width: 0.5, depth: 0.5 }, height: 0.5 });
const cast = [{ id: "a1", model: "x-bot-tpose", x: 0, z: 0, rot: 0, scale: 1 }];
const givenOf = s => new Set(Object.values(s.ids.props).map(p => p.id));
const idOf = (s, studio) => Object.entries(s.ids.props).find(([, p]) => p.id === studio)?.[0] ?? s.ids.left?.find(o => o.studio === studio)?.id;

// --- 1. the choice past the count, and what is said of the rest ---
{
	const far = Array.from({ length: 60 }, (_, n) => crate(n, 5 + n, 0)), bench = { id: "sculpt-b", name: "bench", renderer: "sculpt", x: 70, y: 0, z: 0, rot: 0, footprint: { width: 1.2, depth: 0.4 }, height: 0.45 };
	const near = crate(99, 1, 1), describe = { characters: cast, objects: [...far, bench, near] };
	const plain = studioScene(describe, ON);
	assert.equal(plain.scene.props.length, 40);
	assert.ok(givenOf(plain).has("cube-99") && !givenOf(plain).has("sculpt-b"), "the crate nearest the character is given; the far bench is not");
	assert.equal(plain.scene.left.length, 22, "the 22 left out are told by id");
	assert.ok(plain.scene.left.includes("bench") && plain.ids.left.some(o => o.studio === "sculpt-b"));
	const asked = studioScene(describe, { ...ON, want: ["she sits on the bench", null] });
	assert.ok(givenOf(asked).has("sculpt-b"), "a request that names the bench gives it whole");
	assert.ok(!asked.scene.left.includes("bench"));
	// within the count: no left, the same scene as without a request
	const small = { characters: cast, objects: far.slice(0, 5) };
	assert.deepEqual(studioScene(small, { ...ON, want: ["Crate 3"] }), studioScene(small, ON), "a scene within the count is the same whatever the request names");
	assert.equal(studioScene(small, ON).scene.left, undefined);
	// the writer and the Studio agent are told
	let seen = null, said = null;
	const deps = { studioScene, sceneShapes, readClip: () => ({ frameCount: 48, characters: [{ id: "a1" }], props: [] }), installClip: async () => ({ characterIds: [], objectIds: [], switched: [], ok: true }),
		runScene: async options => { seen = options; return { wallMs: 1, compiles: 1, report: "x\nMissing: none", final: { clip: "c", scene: { characters: [], props: [] }, spec: {} } }; } };
	const done = await runMotion({ words: "x", note: null, memoryKey: null, hub: { command: async () => describe }, workspaceHandle: "w", invoke: async () => ({}), env: { COZYCLAY_FIGURE: "block" }, deps, onScene: (ids, extra) => { said = extra; } });
	assert.match(seen.request, /The Studio scene has 22 more objects, not given here: [^\n]*\bbench\b[^\n]*\. A request that names one gives it whole: name any you need in missing\./);
	assert.equal(done.notGiven, "22 of the scene's objects went to the motion writer by id only, not whole (the start's held lists the ones it has); a request that names one, by its id or name, gives it whole.");
	assert.equal(said.notGiven, done.notGiven, "the start of a background motion says it too");
	console.log("PASS past the count: named and near first; the rest told by id to the writer and as a count to the agent");
}

// --- 2. an id is the object's, whatever is chosen; each way of naming gives the object whole ---
{
	// 70 crates, every third one named "Crate" (a name many share), all 5 m and more from the character
	const objects = Array.from({ length: 70 }, (_, n) => crate(n, 5 + n, 0, n % 3 === 0 ? "Crate" : `Crate ${n}`)), describe = { characters: cast, objects };
	const plain = studioScene(describe, ON), told57 = idOf(plain, "cube-57"), named = studioScene(describe, { ...ON, want: ["x", `a1 uses cube-66, ${told57} and Crate 68`] });
	assert.deepEqual(objects.map(o => idOf(named, o.id)), objects.map(o => idOf(plain, o.id)), "every object has the same id whatever the request names");
	assert.equal(new Set(objects.map(o => idOf(plain, o.id))).size, 70, "and an id of its own");
	// the first 40 keep the ids they had before there was a choice
	assert.deepEqual(objects.slice(0, 40).map(o => idOf(plain, o.id)), studioScene({ characters: cast, objects: objects.slice(0, 40) }, ON).scene.props.map(p => p.id));
	for (const o of plain.ids.left) {
		for (const text of [o.id, o.studio]) assert.ok(givenOf(studioScene(describe, { ...ON, want: [null, `a1 walks to ${text}.`] })).has(o.studio), `${o.studio} is given when the note names ${text}`);
		assert.equal(studioScene(describe, { ...ON, want: [null, `a1 walks to ${o.id}.`] }).scene.props.length, 40, "it takes a place of the count: the 39 nearest beside it");
	}
	const many = studioScene(describe, { ...ON, want: [null, plain.ids.left.map(o => o.studio).join(", ")] });
	assert.deepEqual([many.scene.props.length, many.scene.left.length], [40, 30], "what the request names is given whatever the count: 30 named, the 10 nearest beside them");
	assert.equal(studioScene(describe, { ...ON, want: [null, objects.map(o => o.id).join(", ")] }).scene.props.length, 70, "all 70 when it names them all");
	assert.ok(objects[57].name === "Crate" && told57 !== "Crate", "an object of a shared name has an id of its own");
	assert.ok(["cube-66", "cube-57", "cube-68"].every(id => givenOf(named).has(id)) && !["cube-66", "cube-57", "cube-68"].some(id => givenOf(plain).has(id)), "named by a Studio id, by a told id and by a name: each given");
	const within = givenOf(studioScene(describe, { ...ON, want: ["cube-55-old, xcube-56, cube-570 and cube-5"] }));
	assert.ok(!["cube-55", "cube-56", "cube-57"].some(id => within.has(id)), "an id is named as a whole word: not by a longer id that holds it");
	const byName = studioScene(describe, { ...ON, want: ["the Crate"] });
	assert.equal(objects.filter(o => o.name === "Crate" && givenOf(byName).has(o.id)).length, 24, "a name 24 objects share names them all");
	console.log("PASS ids: the same whatever is chosen; a Studio id, a told id and a name each give the object whole");
}

// --- 3. ties, and a follow-up from the scene as it is now ---
function studioWithTakes() {
	const studio = studioEditor(), takes = new Map();
	const run = async (action, args) => { const r = await studio.run(action, args); if (action === "motion.v4.install") takes.set(args.characterId, { spec: { raw: { objects: {} }, ...(args.lowvis ? { lowvis: structuredClone(args.lowvis) } : {}) } }); return r; };
	const describe = args => ({ ...studio.describe(args), document: { activeSceneId: "s", scenes: [{ id: "s", stage: { characters: [...takes].map(([id, motionTake]) => ({ id, motionTake })) } }] } });
	return { studio, run, takes, describe, hub: { command: async (name, args) => describe(args) } };
}
const motion = async (s, compile, note = "x") => {
	let seen = null;
	const deps = { studioScene, sceneShapes, installClip, addStandIn, standInOf, readClip: () => compile.clip, runScene: async options => { seen = options; return { wallMs: 1, compiles: 1, report: "Made.\nMissing: none", final: { clip: "c", scene: compile.scene, spec: compile.spec } }; } };
	return { done: await runMotion({ words: "x", note, memoryKey: "k", hub: s.hub, workspaceHandle: "w", invoke: s.run, env: { COZYCLAY_FIGURE: "block" }, deps }), seen };
};
const sculpt = async (s, name, size, at) => (await s.run("object.sculpt", { name, placement: { x: at[0], y: 0, z: at[2] }, recipe: recipe(part("box", size, [0, 0, 0])) })).affectedIds[0];
const stage = props => ({ frames: 24, characters: [{ id: "a1", at: [0, 0], heading: 0 }], props });
{
	const s = studioWithTakes();
	const box = await sculpt(s, "box", [0.5, 0.5, 0.5], [2, 0, 0]);
	const m = written(stage([prop("box", [0.5, 0.5, 0.5], [2, 0, 0]), prop("stool", [0.4, 0.45, 0.4], [-1, 0, 1])]), { a1: [[0, "idle"]] });
	await motion(s, m);
	const kept = s.takes.get("a1").spec.lowvis, stool = s.studio.named("stool")[0].id;
	assert.deepEqual(kept.ties, { box, stool }, "the take keeps the Studio object of each prop");
	assert.deepEqual(kept.given, { [box]: "box" }, "and the objects its writer was given, under the ids it was given them");
	await s.run("object.update", { id: stool, patch: { name: "Wooden stool" } });
	s.studio.outside(rows => [{ ...rows.find(r => r.id === box), id: "sculpt-99", name: "box", x: 4 }, ...rows]);
	const count = s.studio.rows().length, again = await motion(s, written(stage([prop("box", [0.5, 0.5, 0.5], [2, 0, 0]), prop("stool", [0.4, 0.45, 0.4], [-1, 0, 1])]), { a1: [[0, "idle"], [10, "idle"]] }));
	assert.ok(again.done.objectIds.includes(box) && again.done.objectIds.includes(stool), "the renamed stand-in and the box another object's name shares join the take's objects");
	assert.equal(s.studio.rows().length, count, "nothing doubled");
	// the box goes; a new object of another size gets its id: no tie
	await s.run("object.remove", { ids: [box] });
	const crateId = await sculpt(s, "crate", [0.9, 0.3, 0.9], [3, 0, 3]);
	assert.equal(crateId, box, "the Studio gives the removed id again");
	const told = studioScene(s.describe({ parts: true }), ON);
	assert.equal(Object.entries(told.ids.props).find(([, p]) => p.id === crateId)[0], "crate", "the new crate is not taken for the box");
	console.log("PASS ties: a rename and a shared name keep the join; an id given again to another object does not");
}
{
	const s = studioWithTakes();
	for (const [n, at] of [["bench", [1, 0, 1]], ["crate A", [3, 0, 0]], ["crate B", [3, 0, 1]], ["crate C", [3, 0, 2]]]) await sculpt(s, n, [0.5, 0.45, 0.5], at);
	const first = studioScene(s.describe({ parts: true }), ON), m = written(stage(first.scene.props.map(({ parts, ...p }) => p)), { a1: [[0, "idle"]] });
	await motion(s, m);
	// nothing changed since: the last scene itself, told as before
	const { seen: same } = await motion(s, m);
	assert.deepEqual(same.kept, { scene: m.scene, spec: m.spec });
	assert.ok(!/since it:/.test(same.request) && same.request.includes("The motion tool already holds them, as if you had sent them: a call may send only edit, scene or look."));
	const id = n => s.studio.named(n)[0].id;
	await s.run("object.update", { id: id("crate A"), patch: { x: 5 } });
	await s.run("object.remove", { ids: [id("crate C")] });
	await sculpt(s, "lamp", [0.3, 1.6, 0.3], [0, 0, 3]);
	const { seen } = await motion(s, m);
	assert.match(seen.request, /The scene it holds is your last scene as the Studio has it now; since it: moved crate_A \[3,0\.225,0\] -> \[5,0\.225,0\]; new lamp; gone crate_C\./);
	assert.deepEqual(seen.kept.scene.props.map(p => [p.id, p.at[0]]), [["bench", 1], ["crate_A", 5], ["crate_B", 3], ["lamp", 0]], "the tool holds the scene as the Studio has it");
	// a take stored before the ties and the given objects were kept: joined by name, moved and gone told, nothing told new
	const old = studioWithTakes();
	for (const [n, at] of [["bench", [1, 0, 1]], ["crate A", [3, 0, 0]]]) await sculpt(old, n, [0.5, 0.45, 0.5], at);
	await motion(old, written(stage(studioScene(old.describe({ parts: true }), ON).scene.props.map(({ parts, ...p }) => p)), { a1: [[0, "idle"]] }));
	const lowvis = old.takes.get("a1").spec.lowvis;
	delete lowvis.ties; delete lowvis.given;
	await old.run("object.update", { id: old.studio.named("crate A")[0].id, patch: { x: 5 } });
	await sculpt(old, "lamp", [0.3, 1.6, 0.3], [0, 0, 3]);
	const { seen: later } = await motion(old, m);
	assert.ok(later.request.includes("since it: moved crate_A [3,0.225,0] -> [5,0.225,0]. When"), later.request);
	assert.deepEqual(later.kept.scene.props.map(p => p.id), ["bench", "crate_A"]);
	console.log("PASS a follow-up: the tool holds the scene as it is now; moved, new and gone are told as such");
}

// --- 4. past the count, a follow-up: the last scene comes back whole beside what the note names ---
{
	const s = studioWithTakes(), crates = Array.from({ length: 70 }, (_, n) => ({ ...crate(n, 2 + n * 0.7, (n % 5) - 2), scaleX: 1, scaleY: 1, scaleZ: 1 }));
	s.studio.outside(() => crates);
	const start = studioScene(s.describe({ parts: true }), { ...ON, want: ["x", "x"] });
	assert.equal(start.scene.props.length, 40);
	// the writer keeps every prop it was given
	const m = written(stage(start.scene.props.map(({ parts, ...p }) => p)), { a1: [[0, "idle"]] });
	const one = await motion(s, m);
	assert.match(one.done.notGiven, /^30 of the scene's objects/);
	const two = await motion(s, m, "a1 goes to Crate 60, then to cube-61 and to Crate_62");
	const told = JSON.parse(two.seen.request.split("\n").find(line => line.startsWith("{\"characters\"")));
	assert.deepEqual(told.props.map(p => p.id), [...start.scene.props.map(p => p.id), "Crate_60", "Crate_61", "Crate_62"], "the 40 of the last scene and the 3 the note names");
	assert.ok(two.seen.request.includes("since it: new Crate_60, Crate_61, Crate_62. When"), "nothing that stands is told gone");
	assert.equal(two.seen.kept.scene.props.length, 43);
	assert.match(two.done.notGiven, /^27 of the scene's objects/);
	// a take stored before the ties were kept, its objects named with a space: joined by the ids its scene holds, so still whole
	const old = studioWithTakes();
	old.studio.outside(() => crates);
	await motion(old, m);
	const lowvis = old.takes.get("a1").spec.lowvis;
	delete lowvis.ties; delete lowvis.given;
	const later = await motion(old, m, "a1 goes to Crate 60, then to cube-61 and to Crate_62");
	assert.equal(JSON.parse(later.seen.request.split("\n").find(line => line.startsWith("{\"characters\""))).props.length, 43);
	assert.ok(!/since it:/.test(later.seen.request) && later.seen.kept.scene.props.length === 40, "nothing told gone or new: the tool holds the last scene, the named crates are in the Studio's list");
	console.log("PASS past the count, a follow-up: the last scene whole, the named objects beside it, nothing told gone");
}

// --- 5. the writer makes a prop under the id of an object it was not given ---
{
	const s = studioWithTakes(), crates = Array.from({ length: 60 }, (_, n) => ({ ...crate(n, 2 + n * 0.7, 0), scaleX: 1, scaleY: 1, scaleZ: 1 }));
	s.studio.outside(() => crates);
	const { done } = await motion(s, written(stage([prop("Crate_59", [0.5, 0.5, 0.5], [1, 0, 1])]), { a1: [[0, "idle"]] }));
	const made = s.studio.rows().find(row => row.name === "Crate_59");
	assert.ok(made && s.studio.row("cube-59").x === crates[59].x, "a new object; the Studio's own stands as it was");
	assert.equal(done.notGiven, `20 of the scene's objects went to the motion writer by id only, not whole (the start's held lists the ones it has); a request that names one, by its id or name, gives it whole. The motion writer made its own Crate_59 (${made.id}): new, beside cube-59 of the Studio, which it was not given.`);
	console.log("PASS a prop made under the id of an object not given: said to the caller");
}
