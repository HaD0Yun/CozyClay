#!/usr/bin/env node
// The writer's tool forms that save it time (the kernel's motion tool: cc-told pi/placed.rs, edit.rs, cc-motion m/floor_place.rs):
// 1. a scene with no spec yet is placed (no motion compiled), and the spec after it compiles the clip of scene and spec sent together;
// 2. edit changes scene entries by id: the same clip as the whole scene sent again; null takes an entry and its actions out;
// 3. a floor target on a prop: the same clip as its [x, z]; a moved prop moves it; a prop that is gone is refused by name;
// 4. the report a compile carries ends the run with no further model call, only when the writer has read a compile
//    before and no row is new or worse; the record's report, and missing and install from that call's fields (a run
//    that ends on a text and no such call: its text, and its Missing and Install lines).
import assert from "node:assert/strict";
import { mkdtempSync, readFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { closeKernel, kernelTool } from "./kernel-clip.mjs";
import { runScene } from "../../src/lowvis/pi/harness.mjs";
import { MODEL, REPORT, fakeWriterProxy as fakeProxy } from "./fake-writer-proxy.mjs";

// the pi registry reads the proxy key from process.env (not from the env runScene is given), as verify-writer-cache-prefix.mjs
// sets it: the fake proxy's address and key, and no proxy of the machine
for (const k of ["CLIPROXY_BASE_URL", "CLIPROXY_API_KEY"]) delete process.env[k];
const fakeWriterProxy = async calls => { const proxy = await fakeProxy(calls); Object.assign(process.env, proxy.env); return proxy; };
const TMP = mkdtempSync(join(tmpdir(), "writer-early-"));
let k = 0;
const tool = async (variant = "studio") => { const n = k++; return kernelTool()({ name: "early", outDir: join(TMP, `out-${n}`), clipFile: join(TMP, `clip-${n}.json`), variant }); };
const clipOf = t => { const c = JSON.parse(readFileSync(t.clipFile, "utf8")); c.stats.buildMs = 0; return JSON.stringify(c); };
const scene = { frames: 96, characters: [{ id: "a", at: [0, 0], heading: 0 }], props: [{ id: "crate", size: [0.5, 0.4, 0.4], at: [1.5, 0.2, 2], turn: 30 }, { id: "rug", size: [1, 0.02, 1], at: [-1, 0.01, 1] }] };
const spec = { a: [[0, "idle"], [10, "walk", { to: [1.2, 1.5] }], [60, "turn", { heading: 90 }]] };

{ // 1. placed, then the spec
	const one = (await tool()), together = (await one.call({ scene, spec }));
	const two = (await tool()), placed = (await two.call({ scene }));
	assert.equal(placed.status, "placed");
	assert.equal(placed.text, "motion 1: scene placed (1 character, 2 props), no spec yet: no motion compiled, nothing measured");
	assert.equal(two.state.last, null, "no compile of the run: nothing to install from it");
	const later = (await two.call({ spec }));
	assert.equal(later.status, "ok", later.text);
	assert.equal(clipOf(one), clipOf(two), "the same clip bytes");
	assert.equal(later.text.replace(/^motion 2:/, "motion 1:").replace(/build [\d.]+ ms/, ""), together.text.replace(/build [\d.]+ ms/, ""), "the same answer as scene and spec sent together, but its number");
	assert.equal(two.state.compiles, 1);
	const bad = (await (await tool()).call({ scene: { ...scene, frames: 1 } }));
	assert.equal(bad.status, "rejected", "a placed scene is checked as any scene");
	const edited = (await tool()); (await edited.call({ scene }));
	assert.equal((await edited.call({ edit: { crate: { at: [1.6, 0.2, 2] } } })).text, "motion 2: scene placed (1 character, 2 props), no spec yet: no motion compiled, nothing measured\nedit: scene: crate at; no spec yet", "a scene edit before any spec places again and says what it did");
	assert.equal((await edited.call({ edit: { a: spec.a } })).status, "ok", "an edit after a placed scene starts the spec");
	// a spec that was sent and does not read as one is refused as before, on the first call and after a compile: the last compiled clip stays on file
	const broken = (await tool()), first = (await broken.call({ scene, spec: "{\"a\": [[0, \"idle\"" }));
	assert.deepEqual([first.status, first.error], ["rejected", "spec: missing. Send spec: { <characterId>: [[frame, verb, options], ...] }"]);
	(await broken.call({ scene, spec }));
	const good = clipOf(broken);
	for (const args of [{ spec: "{\"a\": [[0, \"idle\"" }, {}, { scene }, { edit: { a: [[70, "idle"]] } }, { edit: { crate: { at: [1, 0.2, 2] } } }]) {
		const r = (await broken.call(args));
		assert.equal(r.status, "rejected", JSON.stringify(args));
		assert.match(r.text, /\nThe last compiled clip is unchanged\.$/);
		assert.equal(clipOf(broken), good, `the clip file is still the last compile's after ${JSON.stringify(args)}`);
	}
	console.log("PASS placed: a scene alone is checked and placed, nothing compiled; the spec after it gives the clip and answer of both sent together");
}

{ // 2. scene entries by id
	const moved = { ...scene, props: scene.props.map(p => (p.id === "crate" ? { ...p, at: [2, 0.2, 2.5] } : p)) };
	const whole = (await tool()); (await whole.call({ scene, spec })); (await whole.call({ scene: moved }));
	const byId = (await tool()); (await byId.call({ scene, spec })); const r = (await byId.call({ edit: { crate: { at: [2, 0.2, 2.5] } } }));
	assert.equal(r.status, "ok", r.text);
	assert.match(r.text, /\nedit: scene: crate at; the spec now has 3 actions\n/);
	assert.equal(clipOf(whole), clipOf(byId), "the same clip as the whole scene sent again");
	assert.deepEqual(byId.state.scene, moved, "every other entry byte-equal and in its place");
	const sent = { whole: JSON.stringify({ scene: moved }).length, edit: JSON.stringify({ edit: { crate: { at: [2, 0.2, 2.5] } } }).length };
	assert.ok(sent.edit < sent.whole / 3, JSON.stringify(sent));
	const gone = (await tool()); (await gone.call({ scene, spec: { ...spec, rug: [[30, "hide"]] } }));
	const g = (await gone.call({ edit: { rug: null, frames: 120, b: { at: [1, 0], heading: 180 } } }));
	assert.equal(g.status, "ok", g.text);
	assert.deepEqual([gone.state.scene.props.map(p => p.id), gone.state.scene.frames, gone.state.scene.characters.map(c => c.id), Object.keys(gone.state.spec)], [["crate"], 120, ["a", "b"], ["a"]]);
	const refused = (await tool()); (await refused.call({ scene, spec }));
	const f = (await refused.call({ edit: { crate: { at: [2, 0.2] } } }));
	assert.equal(f.status, "rejected");
	assert.match(f.text, /The edit was not kept: the spec and the scene are as they were before this call\./);
	assert.match((await refused.call({ edit: {} })).text, /\nedit: 0 replaced, 0 added, 0 removed; the spec now has 3 actions\n/, "an edit that names nothing says so, as before");
	assert.deepEqual(refused.state.scene, scene, "a refused scene edit leaves the scene as it was");
	assert.match((await refused.call({ edit: { crate: { colour: "red" } } })).error, /^edit\.crate: colour is no field of a scene entry/);
	assert.match((await refused.call({ edit: { nothing: null } })).error, /the scene has no nothing/);
	console.log(`PASS scene edit: one prop moved by id = the whole scene again (${sent.edit} against ${sent.whole} characters sent), entries out, frames, a new character; refusals leave the scene`);
}

{ // 3. floor targets on a prop
	const t = Math.PI / 6, at = [0.3, 0, -0.5], world = [1.5 + at[0] * Math.cos(t) + at[2] * Math.sin(t), 2 + at[2] * Math.cos(t) - at[0] * Math.sin(t)];
	const plain = (await tool()); (await plain.call({ scene, spec: { a: [[0, "idle"], [10, "walk", { to: world }], [60, "run", { to: [0, 0] }]] } }));
	const onIt = (await tool()); (await onIt.call({ scene, spec: { a: [[0, "idle"], [10, "walk", { to: { on: "crate", at } }], [60, "run", { to: [0, 0] }]] } }));
	assert.equal(clipOf(plain), clipOf(onIt), "the same clip bytes from [x, z] and from the place on the prop");
	const r = (await onIt.call({ edit: { crate: { at: [2.5, 0.2, 1] } } }));
	assert.equal(r.status, "ok", r.text);
	const hips = JSON.parse(readFileSync(onIt.clipFile, "utf8")).characters[0].pos, end = 59 * 17 * 3;
	const want = [2.5 + at[0] * Math.cos(t) + at[2] * Math.sin(t), 1 + at[2] * Math.cos(t) - at[0] * Math.sin(t)];
	assert.ok(Math.hypot(hips[end] - want[0], hips[end + 2] - want[1]) < 0.12, `the walk follows the moved crate: hips at f59 [${hips[end]}, ${hips[end + 2]}], the place [${want}]`);
	const gone = (await onIt.call({ edit: { crate: null } }));
	assert.equal(gone.status, "rejected");
	assert.match(gone.text, /engine error: engine-simple: a walk at frame 10: to names crate, which is no prop of the scene \(props: rug\)/);
	assert.ok(onIt.state.scene.props.some(p => p.id === "crate"), "and the scene keeps the crate");
	const bad = (await (await tool()).call({ scene, spec: { a: [[0, "idle"], [10, "push", { to: { on: "crate", at: [1, 2] } }]] } }));
	assert.match(bad.text, /to\.at wants \[x, y, z\] from crate's centre, got \[1,2\]/);
	const launch = (await tool()); (await launch.call({ scene, spec: { a: [[0, "idle"], [20, "launch", { to: { on: "rug" } }], [50, "idle"]] } }));
	const launchPlain = (await tool()); (await launchPlain.call({ scene, spec: { a: [[0, "idle"], [20, "launch", { to: [-1, 1] }], [50, "idle"]] } }));
	assert.equal(clipOf(launch), clipOf(launchPlain), "a launch's to on a prop");
	console.log("PASS floor place: a walk to a place on a turned prop is the walk to its [x, z], byte for byte; it follows the prop moved by an edit; a prop gone and a bad at are refused by name");
}

{ // 4. the report on a compile
	const t = (await tool());
	const first = (await t.call({ scene, spec, report: REPORT }));
	assert.equal(first.report, undefined);
	assert.match(first.text, /\nThe report was not taken: you have read no compile before this one; the run goes on\.$/);
	const second = (await t.call({ edit: { a: [[60, "turn", { heading: 45 }]] }, report: REPORT }));
	assert.equal(second.report, REPORT, second.text);
	assert.doesNotMatch(second.text, /The report was not taken/);
	const worse = (await tool()); (await worse.call({ scene: { ...scene, props: [{ id: "box", size: [0.4, 0.4, 0.4], at: [0, 0.2, 2], moves: true }] }, spec: { a: [[0, "idle"]] } }));
	const w = (await worse.call({ spec: { a: [[0, "idle"], [10, "walk", { to: [0, 2] }]] }, report: REPORT }));
	assert.ok(w.told.some(row => !row.was), "this compile tells a new row");
	assert.match(w.text, /\nThe report was not taken: \d+ of this compile's rows (is|are) new or worse than in the compile before; the run goes on\.$/);
	assert.equal(w.report, undefined);
	console.log("PASS report on a compile: taken only after a compile the writer has read and with no row new or worse");
}

{ // the run ends on the report a compile carries: one model call fewer than with a closing message
	const proxy = await fakeWriterProxy([{ scene }, { spec }, { edit: { a: [[60, "turn", { heading: 45 }]] }, report: REPORT }]);
	const run = await runScene({ compileTool: kernelTool(), name: "early-run", request: "a walks to the crate.", model: MODEL, effort: "medium", variant: "studio", env: proxy.env, outDir: join(TMP, "run-new") });
	await proxy.close();
	assert.equal(run.infraError, null, JSON.stringify(run.infraError));
	assert.deepEqual([run.modelCalls, run.shots, run.compiles, run.finished, run.report, run.missing, run.reportedOn, run.endedBy], [3, 3, 2, true, REPORT, "none", 3, "the model's report on motion 3"]);
	assert.deepEqual([run.install, run.fields], [null, { via: "report call", given: [], fromText: ["missing"] }], "install left out: null (installed); missing left out: the report's own Missing line, as before the fields");
	assert.ok(run.placedMs <= run.firstCompileMs, "placed before the first compile");
	const closing = await fakeWriterProxy([{ scene, spec }, { edit: { a: [[60, "turn", { heading: 45 }]] } }]);
	const old = await runScene({ compileTool: kernelTool(), name: "early-old", request: "a walks to the crate.", model: MODEL, effort: "medium", variant: "studio", env: closing.env, outDir: join(TMP, "run-old") });
	await closing.close();
	assert.deepEqual([old.modelCalls, old.compiles, old.finished, old.report, old.missing, old.reportedOn, old.placedMs], [3, 2, true, REPORT, "none", undefined, undefined]);
	assert.deepEqual(old.fields, { via: "text", given: ["missing"] }, "a run that ends on a text and no report call: its Missing line, as before the fields");
	assert.equal(JSON.stringify(old.final.spec), JSON.stringify(run.final.spec), "the same final spec");
	const both = await fakeWriterProxy([{ scene, spec }, { edit: { a: [[60, "turn", { heading: 45 }]] }, report: REPORT, missing: "none", install: false }]);
	const two = await runScene({ compileTool: kernelTool(), name: "early-two", request: "a walks to the crate.", model: MODEL, effort: "medium", variant: "studio", env: both.env, outDir: join(TMP, "run-two") });
	await both.close();
	assert.deepEqual([two.modelCalls, two.compiles, two.finished, two.report, two.missing], [2, 2, true, REPORT, "none"]);
	assert.deepEqual([two.install, two.fields], [false, { via: "report call", given: ["missing", "install"], fromText: [] }], "missing and install: false of the report's call are the record's");
	assert.equal(JSON.stringify(two.final.spec), JSON.stringify(old.final.spec));
	// two calls in one message, the report on the first: the message's calls do not all carry a taken report, so the run
	// goes on, and the report and the final spec are those the run ends with
	const pair = await fakeWriterProxy([{ scene, spec }, [{ edit: { a: [[60, "turn", { heading: 45 }]] }, report: "Too early.\nMissing: all" }, { edit: { a: [[60, "turn", { heading: 30 }]] } }]]);
	const went = await runScene({ compileTool: kernelTool(), name: "early-pair", request: "a walks to the crate.", model: MODEL, effort: "medium", variant: "studio", env: pair.env, outDir: join(TMP, "run-pair") });
	await pair.close();
	assert.deepEqual([went.modelCalls, went.compiles, went.finished, went.report, went.missing, went.reportedOn, went.endedBy, went.final.spec.a.at(-1)], [3, 3, true, REPORT, "none", undefined, "the model's report", [60, "turn", { heading: 30 }]]);
	console.log(`PASS run: the report on the last compile ends the run: 2 compiles in ${two.modelCalls} model calls, ${old.modelCalls} with a closing message, ${run.modelCalls} with the scene placed first`);
}
await closeKernel();
