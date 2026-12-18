#!/usr/bin/env node
// shot.frame with candidates (src/commands/shot-candidates.js) on the shared framing planner (frameDraft): each candidate
// answers the measures one frame_shot answers, nothing is written for them, and the one the call names is framed as an
// ordinary call frames it. On generated sets (a subject and walls in random places), the calls a scripted agent needs to
// reach a framing whose subject is not occluded: one exact framing per call, checked, until one is clear (before), against
// one call with every candidate and install "clear" (after).
import assert from "node:assert/strict";
import { createSceneObject } from "../../src/kernel/doc-store.js";
import { createCharacterEntry } from "../../src/scenes.js";
import { createShotAuthoringDocument } from "../../src/shot-authoring.js";
import { validateStudioCommand } from "../../src/studio-agent-protocol.js";
import { frameDraft } from "../../src/studio-agent-commands.js";
import { framedOrCandidates, CANDIDATE_INPUT } from "../../src/commands/shot-candidates.js";
import { declarations } from "../../src/commands/shot.js";

function fixture(walls) {
	const state = { host: { workspaceId: "w", documentEpoch: "d", sceneId: "s", sceneEpoch: "e" }, frame: 0, frameCount: 144, floorY: 0, activeCharacterId: "alex", selectedShotId: null,
		objects: walls.map(([x, z, w, d], k) => ({ ...createSceneObject("cube"), id: `wall-${k}`, x, y: 0, z, scaleX: w, scaleY: 2.5, scaleZ: d })),
		characters: [createCharacterEntry({ id: "alex", subject: "Alex" })], shotDocument: createShotAuthoringDocument({ frameCount: 144 }),
		camera: { position: { x: 0, y: 1.6, z: 5 }, lookAt: { x: 0, y: 1, z: 0 }, focalMm: 35 }, filmback: { sensorId: "fullFrame", aspectRatio: 16 / 9 }, manual: false };
	const ports = { bounds: ({ entity }) => (entity.renderer ? { min: { x: entity.x - entity.scaleX / 2, y: 0, z: entity.z - entity.scaleZ / 2 }, max: { x: entity.x + entity.scaleX / 2, y: 2.5, z: entity.z + entity.scaleZ / 2 } }
		: { min: { x: entity.x - 0.25, y: 0, z: entity.z - 0.15 }, max: { x: entity.x + 0.25, y: 1.8, z: entity.z + 0.15 } }) };
	const measure = args => frameDraft(validateStudioCommand({ name: "frame_shot", args }), state, ports);
	let writes = 0;
	const framed = args => { const plan = measure(args); Object.assign(state, plan.draft); writes++; return { affectedIds: plan.affectedIds, summary: `Framed Shot 1: ${plan.checks.derivedSize} at frame 0, 1 camera key.`, checks: plan.checks, warnings: plan.warnings }; };
	return { state, measure, framed, writes: () => writes };
}
let seed = 7;
const rand = () => ((seed = (seed * 16807) % 2147483647) / 2147483647);
const cameras = n => Array.from({ length: n }, (_, k) => { const a = (k / n) * 2 * Math.PI; return { exact: { position: { x: 4 * Math.sin(a), y: 1.6, z: 4 * Math.cos(a) }, lookAt: { x: 0, y: 1, z: 0 }, focalMm: 35 } }; });

// the schema: shot.frame takes candidates in place of framing; the frame_shot tool's own schema is unchanged
const decl = declarations.find(row => row.id === "shot.frame");
assert.ok(decl.input.oneOf.includes(CANDIDATE_INPUT));
assert.equal("candidates" in validateStudioCommand({ name: "frame_shot", args: { subjectIds: ["alex"], framing: cameras(1)[0] } }).args, false);

// one set by hand: a wall in front of the first camera
{
	const f = fixture([[0, 2.2, 3, 0.2]]), before = JSON.stringify(f.state);
	const out = framedOrCandidates({ subjectIds: ["alex"], candidates: cameras(4) }, f);
	assert.equal(JSON.stringify(f.state), before, "install none (the default) writes nothing");
	assert.equal(out.summary, "Measured 4 candidates (checks.candidates). None framed.");
	assert.equal(out.checks.candidates.length, 4);
	const [first, second] = out.checks.candidates;
	assert.equal(first.occluded, true);
	assert.deepEqual(first.occludedBy, ["wall-0"]);
	assert.equal(second.occluded, false);
	// every row agrees with the measure of that one framing alone
	for (const row of out.checks.candidates) {
		const alone = f.measure({ subjectIds: ["alex"], framing: cameras(4)[row.n - 1] });
		assert.deepEqual([row.derivedSize, row.clipped, row.occluded, row.behindCamera], [alone.checks.derivedSize, Boolean(alone.checks.clipped), Boolean(alone.checks.occluded), Boolean(alone.checks.behindCamera)]);
		assert.equal(row.screenFraction, Math.round(alone.checks.screenFraction * 1000) / 1000);
	}
	const picked = framedOrCandidates({ subjectIds: ["alex"], candidates: cameras(4), install: "clear" }, f);
	assert.equal(f.writes(), 1, "one framing written");
	const key = f.state.shotDocument.shots[0].cameraKeys[0].framing.pos;
	assert.ok(Math.abs(key.x - 4) < 1e-6 && Math.abs(key.z) < 1e-6, "the second candidate's camera is the shot's key");
	assert.match(picked.summary, /^Measured 4 candidates \(checks\.candidates\)\. Framed 2: Shot 1/);
	// the framed one's own checks, as the plain call answers them, beside the rows
	assert.equal(picked.checks.derivedSize, picked.checks.candidates[1].derivedSize);
	assert.deepEqual(picked.checks.candidates, out.checks.candidates);
	assert.throws(() => framedOrCandidates({ subjectIds: ["alex"], candidates: cameras(4), install: 9 }, f), /there are 4 candidates/);
	// a framing the planner refuses is a row with its reason; what refuses every candidate refuses the call, as one framing
	const still = { exact: { position: { x: 0, y: 1, z: 0 }, lookAt: { x: 0, y: 1, z: 0 }, focalMm: 35 } };
	const mixed = framedOrCandidates({ subjectIds: ["alex"], candidates: [still, cameras(4)[1]], install: "clear" }, fixture([]));
	assert.match(mixed.checks.candidates[0].refused, /^INVALID_ARGUMENT: Camera position and aim /);
	assert.match(mixed.summary, /Framed 2:/);
	assert.throws(() => framedOrCandidates({ subjectIds: ["alex"], candidates: [still, cameras(4)[1]], install: 1 }, fixture([])), /install 1: that candidate was refused/);
	assert.throws(() => framedOrCandidates({ subjectIds: ["nobody"], candidates: cameras(2) }, fixture([])), error => error.code === "STALE_TARGET" && /no character nobody/.test(error.message));
	console.log("PASS candidates: each row the measure of that framing alone; none written by default; clear frames the first clear one; refusals");
}

// generated sets: calls to reach an unoccluded framing, before (one per call) and after (one call)
{
	let sets = 0, before = 0, after = 0, unreachable = 0, agree = 0;
	for (let s = 0; s < 60; s++) {
		const walls = Array.from({ length: 1 + Math.floor(rand() * 4) }, () => { const a = rand() * 2 * Math.PI, r = 1.2 + rand() * 1.6; return [r * Math.sin(a), r * Math.cos(a), 0.5 + rand() * 2.5, 0.2]; });
		const list = cameras(8);
		const one = fixture(walls);
		let calls = 0, found = null;
		for (const framing of list) { calls++; const plan = one.measure({ subjectIds: ["alex"], framing }); if (!plan.checks.occluded && !plan.checks.clipped && !plan.checks.behindCamera) { found = framing; break; } }
		const many = fixture(walls), out = framedOrCandidates({ subjectIds: ["alex"], candidates: list, install: "clear" }, many);
		sets++; before += calls; after += 1;
		const installed = /Framed (\d):/.exec(out.summary)?.[1] ?? null;
		if (!found) { unreachable++; assert.equal(installed, null); assert.match(out.summary, /None framed: no candidate is clear\.$/); continue; }
		assert.equal(list[installed - 1], found, "the same framing as the one-by-one search");
		agree++;
	}
	console.log(`PASS generated: ${sets} sets, calls to an unoccluded framing ${before} one per call vs ${after} with candidates (${agree} found the same framing, ${unreachable} had none clear: answered so)`);
}

// through the real bus (the shots domain, the registered action): the rows are the receipt's checks.candidates whatever
// its status (a call that frames none changes nothing and answers "noop"), for every origin, whole for 8 candidates; a
// framed candidate leaves the shot the plain shot.frame of that framing leaves; a candidate reads the spellings one
// framing reads
{
	const { shotsFixture, seedShot } = await import("./shots-fixture.mjs");
	const fresh = () => { const f = shotsFixture(); f.shots.load({ shots: [seedShot()], frameCount: 120, camera: f.actual.readStudioState().camera }); f.live.current.timeline.currentFrame = 12; return f; };
	const strip = slices => JSON.stringify(slices).replace(/"(id|keyId)":"[^"]+"/g, '"$1":"-"');
	for (const origin of ["agent", "mcp", "cli", "ui"]) {
		const f = fresh(), before = JSON.stringify(f.snapshot());
		const none = f.run("shot.frame", { subjectIds: ["actor-a"], candidates: cameras(8) }, origin);
		assert.equal(none.ok, true, JSON.stringify(none));
		assert.deepEqual([none.status, none.summary, none.checks.candidates.length, JSON.stringify(f.snapshot()) === before], ["noop", "Measured 8 candidates (checks.candidates). None framed.", 8, true], origin);
		const picked = f.run("shot.frame", { subjectIds: ["actor-a"], candidates: cameras(8), install: 3 }, origin);
		assert.deepEqual(picked.checks.candidates, none.checks.candidates, `${origin}: the same rows with a candidate framed`);
		const g = fresh(), plain = g.run("shot.frame", { subjectIds: ["actor-a"], framing: cameras(8)[2] }, origin);
		assert.equal(strip(f.snapshot()), strip(g.snapshot()), `${origin}: the shot slice of the plain call`);
		const { candidates: _rows, ...own } = picked.checks;
		assert.deepEqual(own, plain.checks, `${origin}: the framed candidate's checks are the plain call's`);
		assert.deepEqual([picked.checks.candidates[2].derivedSize, picked.checks.candidates[2].clipped], [plain.checks.derivedSize, plain.checks.clipped]);
		f.dispose(); g.dispose();
	}
	const f = fresh(), g = fresh();
	const words = f.run("shot.frame", { subjectIds: ["actor-a"], candidates: [{ intent: { size: "medium", view: "side" } }, { intent: { size: "wide", view: "front" } }], install: 1 }, "agent");
	const single = g.run("shot.frame", { subjectIds: ["actor-a"], framing: { intent: { size: "medium", view: "side" } } }, "agent");
	assert.equal(words.ok, true, JSON.stringify(words));
	assert.equal(strip(f.snapshot()), strip(g.snapshot()));
	assert.equal(single.ok, true);
	// calls that were refused before the candidates variant are refused with the same words: a call without framing
	// names the framing it lacks (not the candidates), and the refusals of the two forms mixed name what is not allowed
	for (const origin of ["agent", "mcp"]) {
		const bare = f.run("shot.frame", { subjectIds: ["actor-a"] }, origin);
		assert.deepEqual([bare.ok, bare.code, bare.message, bare.phase], [false, "INVALID_ARGUMENT", "$.args: missing required field \"framing\".", "admission"], origin);
		assert.equal(f.run("shot.frame", { subjectIds: ["actor-a"], install: 2 }, origin).message, "$.args: missing required field \"framing\".");
		assert.match(f.run("shot.frame", { subjectIds: ["actor-a"], framing: cameras(1)[0], candidates: cameras(2) }, origin).message, /unknown field "candidates"/);
		assert.match(f.run("shot.frame", { subjectIds: ["actor-a"], candidates: cameras(1) }, origin).message, /candidates: expected 2 to 8 items, got 1/);
	}
	f.dispose(); g.dispose();
	console.log("PASS on the bus: the rows ride on every receipt (noop too), all origins; a framed candidate equals the plain call; crew spellings; a call without framing is refused for the framing");
	process.exit(0);
}
