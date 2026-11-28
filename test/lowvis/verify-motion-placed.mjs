#!/usr/bin/env node
// The draft from a scene the writer placed before its spec (pi/placed.mjs, bin/agent/motion-draft.mjs): the agent is
// answered the draft's stand-ins before any motion compiles; the first compile then moves, adds and drops props, and the
// draft's update says so with the next answer of the agent's tools; the stand-in the agent shaped is kept; the install
// says what it changed since the draft (propsSet). The first compile of a placed scene answers an update though no prop
// changed (its contacts and floor are the first the agent gets); updates the agent did not read lose nothing; a placed
// scene with no motion after it removes its untouched stand-ins and says so; the install never waits for an update
// queued behind it. On the real door, runMotion, install and an editor of the Studio's reducers.
import assert from "node:assert/strict";
import { part, prop, recipe, scriptedWriter, stage, studioEditor, tick, turn, written } from "./studio-draft-harness.mjs";

const bench = prop("bench", [1.2, 0.45, 0.4], [1, 0, 1]), crate = prop("crate", [0.5, 0.3, 0.4], [-1, 0, 1]), mat = prop("mat", [1, 0.02, 1], [0, 0, 2]);
const placedScene = stage([bench, crate]), idle = { a1: [[0, "idle"]] };
const benchAt = x => stage([{ ...bench, at: [x, bench.at[1], 1] }, crate]);
const moved = stage([{ ...bench, at: [1.4, bench.at[1], 1] }, mat]); // bench moved 0.4 m, crate dropped, mat new
const look = recipe(part("seat", [1.2, 0.04, 0.4], [0, 0.41, 0]), part("leg", [0.04, 0.41, 0.04], [0, 0, 0]));
const placed = scene => ({ placed: true, ...written(scene, {}) });
{
	const studio = studioEditor(), writer = scriptedWriter([placed(placedScene), written(moved, idle), written(moved, { a1: [[0, "idle"], [30, "turn", { heading: 90 }]] })]);
	const t = turn({ studio, writer, key: "placed" });
	assert.deepEqual((await t.call).held, ["a1"]);
	const events = [];
	let draft = null;
	const early = t.result().then(value => { draft = value; events.push("draft answered"); });
	assert.equal(draft, null);
	events.push("scene placed"); await writer.step();
	await early;
	events.push("compile 2 not yet run");
	assert.deepEqual(events, ["scene placed", "draft answered", "compile 2 not yet run"], "the draft is answered once the scene is placed, before any compile");
	assert.deepEqual([draft.draft, draft.compile, draft.standIns.map(line => line.split(" (")[0]), draft.contacts, draft.facts], [true, 1, ["bench", "crate"], undefined, undefined], "its stand-ins, no contacts, no facts: no motion yet");
	assert.match(draft.note, /^A draft: the motion writer's scene, placed before any motion of it is compiled\. Until an update \(update: true\) used is the boxes and where the bodies stand, and there are no contacts;/);
	const benchId = studio.named("bench")[0].id, crateId = studio.named("crate")[0].id;
	assert.equal((await t.tools.sculpt({ id: benchId, recipe: look })).motion, undefined, "nothing new to tell yet");
	const shapedLook = structuredClone(studio.row(benchId).recipe);
	await writer.step(); events.push("compile 2");
	const told = (await t.tools.sculpt({ id: benchId, recipe: look })).motion;
	assert.equal(told.draft.update, true);
	assert.deepEqual(told.draft.changed, [
		`bench (${benchId}): base [1, 0, 1] -> [1.4, 0, 1] in the motion; its stand-in stays as it is until the install (the result's propsSet says what that set)`,
		"mat: new in the motion, base [0, 0, 2]; the install adds its stand-in",
		`crate (${crateId}): no longer in the motion; the install removes its stand-in when it is not changed, and keeps it otherwise`,
	], "what moved, what is new and what is gone, against the props the stand-ins were made from; places as bases, as standIns tells them");
	assert.match(told.draft.used, /The bodies cross the floor: a1 within/); // per body (motion-sides.mjs travelsOf)
	assert.equal((await t.tools.sculpt({ id: benchId, recipe: look })).motion, undefined, "the update is told once");
	await writer.step(); await writer.step();
	const done = await t.result();
	assert.equal(done.installed, true);
	assert.deepEqual(studio.row(benchId).recipe, shapedLook, "the look the agent gave the stand-in is kept");
	assert.equal(studio.row(crateId), undefined, "the untouched stand-in of the dropped crate is removed at the install");
	assert.ok(studio.named("mat").length === 1 && done.propsSet.some(line => line.startsWith("mat (")), "the new mat is added and said");
	console.log(`PASS placed draft: answered before any compile (${events.join(" -> ")}); the first compile's moved, new and dropped props are told once as an update; the shaped stand-in is kept; the install says the rest`);
}
{ // the first compile of a placed scene whose props did not change: its contacts and floor reach the agent
	const walk = { a1: [[0, "idle"], [4, "walk", { to: [-0.7, 0.5] }], [40, "pose", { R: { on: "crate" }, over: 12 }]] };
	const studio = studioEditor(), writer = scriptedWriter([placed(placedScene), written(placedScene, walk), written(placedScene, { a1: [...walk.a1, [56, "pose", { look: "bench" }]] })]), t = turn({ studio, writer, key: "placed-same" });
	await t.call;
	const first = t.result(); await writer.step();
	const draft = await first, benchId = studio.named("bench")[0].id, crateId = studio.named("crate")[0].id;
	assert.equal(draft.contacts, undefined);
	await writer.step();
	const told = (await t.tools.sculpt({ id: benchId, recipe: look })).motion;
	assert.deepEqual([told.draft.update, told.draft.compile, told.draft.changed, told.draft.standIns], [true, 2, [], undefined], "an update with nothing changed of the props");
	assert.ok(told.draft.contacts?.some(line => line.startsWith(`crate (${crateId}), where bodies meet it:`)), JSON.stringify(told.draft));
	assert.notEqual(told.draft.used, draft.used, "the floor the bodies cross is now the compile's");
	await writer.step();
	assert.equal((await t.tools.sculpt({ id: benchId, recipe: look })).motion?.draft, undefined, "a later compile with the same props answers no update");
	await writer.step();
	assert.equal((await t.result()).installed, true);
	// asked only after the first compile: one answer, the placed draft with the update in it
	const late = scriptedWriter([placed(placedScene), written(placedScene, walk)]), t2 = turn({ studio: studioEditor(), writer: late, key: "placed-late" });
	await t2.call; await late.step(); await late.step();
	const merged = await t2.result();
	assert.deepEqual([merged.draft, merged.update, merged.compile, merged.changed, merged.contacts?.length > 0, /placed before any motion of it is compiled/.test(merged.note)], [true, true, 2, [], true, true]);
	console.log("PASS placed, same props: the first compile answers an update with its contacts and floor; a later one with the same props none; asked late, the draft carries the update");
}
{ // two updates before the agent's next call: the lines are against the stand-ins, so the unread one loses nothing; back at the draft's places is said
	const studio = studioEditor(), writer = scriptedWriter([written(placedScene, idle), written(benchAt(1.3), idle), written(benchAt(1.7), idle), written(placedScene, idle)]), t = turn({ studio, writer, key: "twice" });
	await t.call;
	const first = t.result(); await writer.step(); await first;
	const benchId = studio.named("bench")[0].id, crateId = studio.named("crate")[0].id;
	await writer.step(); await writer.step();
	const told = (await t.tools.update({ id: crateId, patch: { rot: 10 } })).motion;
	assert.deepEqual(told.draft.changed, [`bench (${benchId}): base [1, 0, 1] -> [1.7, 0, 1] in the motion; its stand-in stays as it is until the install (the result's propsSet says what that set)`]);
	await writer.step();
	assert.deepEqual((await t.tools.update({ id: crateId, patch: { rot: 20 } })).motion.draft.changed, ["no prop differs from the draft's stand-ins any more"]);
	await writer.step();
	assert.equal((await t.result()).installed, true);
	// more than 12 props changed: 12 lines and the count of the rest
	const many = Array.from({ length: 15 }, (_, i) => prop(`box${i}`, [0.3, 0.3, 0.3], [-3 + i * 0.5, 0, 3])), shifted = many.map(p => ({ ...p, at: [p.at[0], p.at[1], 3.5] }));
	const wide = scriptedWriter([written(stage(many), idle), written(stage(shifted), idle)]), t2 = turn({ studio: studioEditor(), writer: wide, key: "many" });
	await t2.call; await wide.step(); await wide.step();
	const all = (await t2.result()).changed;
	assert.deepEqual([all.length, all[12]], [13, "and 3 more props differ (the result's propsSet says each at the install)"]);
	console.log("PASS updates: told against the props the stand-ins were made from; a motion back at them says so; past 12 lines the rest is counted");
}
{ // a placed scene, then the writer ends on a report with no compile: the untouched stand-ins go, the shaped one stays, and it is said
	const studio = studioEditor(), writer = scriptedWriter([placed(placedScene)]), t = turn({ studio, writer, key: "placed-none" });
	await t.call;
	const first = t.result(); await writer.step(); await first;
	const benchId = studio.named("bench")[0].id, crateId = studio.named("crate")[0].id;
	await t.tools.sculpt({ id: benchId, recipe: look });
	await writer.step();
	const done = await t.result();
	assert.deepEqual([done.installed, done.notInstalled], [false, `The motion writer compiled no motion. The draft's stand-ins: removed ${crateId} (not changed since the draft); left ${benchId} (changed meanwhile).`]);
	assert.deepEqual(studio.rows().map(row => row.id), [benchId]);
	console.log("PASS placed, no motion: the result says what became of the draft's stand-ins");
}
{ // one call of the agent holds the scene while the writer compiles twice (the second moves a prop) and ends: the install answers
	const studio = studioEditor({ slow: action => (action === "object.update" ? 300 : 0) }), writer = scriptedWriter([written(placedScene, idle), written(benchAt(1.3), idle)]), t = turn({ studio, writer, key: "held" });
	await t.call;
	const lamp = (await t.tools.add({ kind: "cube", name: "lamp", placement: { x: -2, y: 0, z: -2 } })).affectedIds[0];
	const slow = t.tools.update({ id: lamp, patch: { rot: 15 } });
	await tick();
	await writer.step(); await writer.step(); await writer.step();
	await slow;
	let answer = null;
	for (let k = 0; k < 3 && !answer?.installed; k++) answer = await Promise.race([t.result(), new Promise(done => setTimeout(() => done("no answer"), 5000))]);
	assert.equal(answer?.installed, true, `the install does not wait for an update queued behind it: ${JSON.stringify(answer).slice(0, 200)}`);
	console.log("PASS held: an update made while one call holds the scene runs before the install");
}
