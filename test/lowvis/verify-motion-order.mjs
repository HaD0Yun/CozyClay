#!/usr/bin/env node
// Either order works for the Studio model (the prompt asks for motion first): on the real door, runMotion,
// studioScene and installClip with a scripted writer,
//  - set first: the agent builds a bench, then calls motion; the writer is given the bench (its request's scene holds it),
//    writes against it, and the install makes no stand-in for it: one bench, the agent's own;
//  - motion first: the draft makes the bench as a stand-in, as before.
import assert from "node:assert/strict";
import { part, prop, recipe, scriptedWriter, stage, studioEditor, turn, written } from "./studio-draft-harness.mjs";

const benchScene = written(stage([prop("bench", [1.2, 0.45, 0.4], [1, 0, 1])]), { a1: [[0, "idle"]] });

// set first
{
	const studio = studioEditor();
	await studio.run("object.sculpt", { name: "bench", placement: { x: 1, y: 0, z: 1 }, recipe: recipe(part("seat", [1.2, 0.45, 0.4], [0, 0, 0])) });
	const built = studio.named("bench")[0];
	const writer = scriptedWriter([benchScene]);
	const t = turn({ studio, writer });
	const started = await t.call;
	assert.deepEqual(started.held.sort(), ["a1", built.id].sort(), "the motion holds the agent's bench");
	await writer.started();
	assert.match(writer.requests[0], /bench/, "the writer's request gives it the bench");
	await writer.step();
	await writer.step();
	const done = await t.result();
	assert.equal(done.installed, true, JSON.stringify(done));
	assert.deepEqual(studio.named("bench").map(row => row.id), [built.id], "one bench: the agent's, no stand-in beside it");
	assert.equal(studio.row(built.id).made, undefined, "it is not marked as a stand-in");
	assert.ok(done.used.includes(`${built.id} (bench)`), done.used);
	console.log("PASS set first: the writer is given the built bench and the install makes no stand-in for it");
}

// motion first
{
	const studio = studioEditor();
	const writer = scriptedWriter([benchScene]);
	const t = turn({ studio, writer });
	await t.call;
	const early = t.result();
	await writer.step();
	const draft = await early;
	assert.equal(draft.draft, true);
	assert.equal(studio.named("bench").length, 1, "the draft's stand-in");
	await writer.step();
	const done = await t.result();
	assert.equal(done.installed, true);
	assert.equal(studio.named("bench").length, 1);
	console.log("PASS motion first: the draft makes the bench as a stand-in, as before");
}
