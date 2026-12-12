#!/usr/bin/env node
// The motion writer reads what its scene needs, hears what changed once, and reports in fields:
// 1. the manual's rare words (manual-parts.mjs) keep a line in the always-read text and their detail is told once: with
//    the request when the Studio scene or the kept motion has the thing, else in the answer to the first call that has
//    it; a spec of each such word compiles the same clip as before (the engine is untouched);
// 2. the blocks a compile recomputes every call (hush.mjs) are said once, then only what changed, with the call that told it;
// 3. the report's missing and install are fields of the report's call, kept in the record and handed back by runMotion;
// 4. the kept motion's baseline is compiled while the first answer is written (the request is not held back for it);
//    with a heard change count, an unchanged Studio is not read again;
// 5. the record counts what the measurement reads (run-counts.mjs).
// Every scene, spec and request here is made up for this test.
import assert from "node:assert/strict";
import { mkdtempSync, readFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { runScene } from "../../src/lowvis/pi/harness.mjs";
import { closeKernel, kernelTool, told as kernelRead } from "./kernel-clip.mjs";
import { runMotion } from "../../bin/agent/motion-run.mjs";
import { studioScene } from "../../src/lowvis/studio/scene.js";
import { scriptedProvider } from "./writer-wire.mjs";

// the manual and its parts as the kernel builds them (cc-kernel told.prompt, told.manualPart, told.manualParts, told.off)
const systemPrompt = (variant, off = []) => kernelRead("told.prompt", { variant, off }).text;
const manualPart = (name, variant, off = []) => kernelRead("told.manualPart", { name, variant, off }).text;
const partsUsed = ({ scene, spec, bodies }) => kernelRead("told.manualParts", { scene, spec, bodies, variant: "studio" }).names; // studio has tilt and body
const OFF = kernelRead("told.off").off;
const createCompileTool = options => kernelTool()(options);

for (const k of ["CLIPROXY_BASE_URL", "CLIPROXY_API_KEY", "COZYCLAY_MOTION_OFF"]) delete process.env[k];
const TMP = mkdtempSync(join(tmpdir(), "writer-on-use-"));
let k = 0;
const dir = () => join(TMP, `d${k++}`);
const tool = async () => { const d = dir(); return createCompileTool({ name: "on-use", outDir: d, clipFile: join(d, "clip.json"), variant: "studio" }); };
const told = text => text.match(/detail of \w+ \(said once\)/g) ?? [];
// slowly(server): the provider begins each answer at once (its first block's first delta) and writes the rest 400 ms later, as a model that takes time to write
const slowly = server => {
	const [serve] = server.listeners("request");
	server.removeAllListeners("request");
	server.on("request", (req, res) => {
		const end = res.end.bind(res);
		if (!req.url.includes("/models")) res.end = body => { let cut = 0; for (let i = 0; i < 3; i++) cut = body.indexOf("\n\n", cut) + 2; res.write(body.slice(0, cut)); setTimeout(() => end(body.slice(cut)), 400); return res; };
		serve(req, res);
	});
};
const scripted = async (calls, options, tune = () => {}) => {
	const provider = await scriptedProvider({ calls });
	tune(provider.server);
	Object.assign(process.env, { CLIPROXY_BASE_URL: provider.base, CLIPROXY_API_KEY: "test-key" });
	try { return { record: await runScene({ compileTool: kernelTool(), name: `on-use-${k}`, model: "claude-opus-5-5", effort: "medium", variant: "studio", env: process.env, outDir: dir(), ...options }), requests: provider.requests.map(b => JSON.parse(b)) }; } finally { provider.close(); }
};

{ // 1. the always-read line of each word, its detail on use, the same clip
	const manual = systemPrompt("studio");
	for (const name of ["line", "launch", "mass", "tilt", "body"]) {
		const text = manualPart(name, "studio");
		assert.ok(text && !manual.includes(text.split("\n")[1] ?? text), `${name}: its detail is not in the always-read text`);
	}
	for (const line of ["mass: its kilograms (detail on use).", "launch {to?:[x,z], heading?, vel?:[x,y,z]}", "tie {at, to, over?} | over {to} | untie {at?, to?} | hide | show", "In pose: tilt: [pitch, roll]", "tint is its colour, \"#rrggbb\" (detail on use)", "no knots, coils or wraps", "a rope, cable, strap"]) assert.ok(manual.includes(line), `the always-read text keeps: ${line}`);
	assert.equal(manualPart("body", "studio", ["body"]), null, "a part of a step switched off is not told");
	assert.ok(!systemPrompt("studio").includes("Install: no") && !systemPrompt("studio").includes("not a gate"), "the Install line and the gate sentence the code contradicted are gone");
	assert.ok(systemPrompt("base").includes("Missing: <what the engine could not express, or none>"), "a variant without the report's fields keeps its Missing line");
	assert.deepEqual(partsUsed({ scene: { characters: [{ id: "a", scale: 1.1 }], props: [{ id: "r", line: { length: 1, thick: 0.02 } }, { id: "s", mass: 3 }] }, spec: { a: [[0, "launch", {}], [9, "pose", { shift: [0, 0.1, 0] }]], s: [[0, "launch", { vel: [0, 1, 0] }]] }, feature: { tilt: true, body: true } }), ["line", "launch", "mass", "tilt", "body"]);
	assert.deepEqual(partsUsed({ scene: { characters: [{ id: "a" }], props: [{ id: "s" }] }, spec: { s: [[0, "launch", { vel: [0, 1, 0] }]] }, feature: { tilt: true, body: true } }), [], "a prop's launch is no body's launch");
	const scene = { frames: 96, characters: [{ id: "a", at: [0, 0], heading: 0 }], props: [] }, spec = { a: [[0, "idle"], [20, "launch", { to: [0, 1] }], [60, "idle"]] };
	const t = (await tool()), first = (await t.call({ scene, spec })), again = (await t.call({ edit: { a: [[70, "turn", { heading: 30 }]] } }));
	assert.deepEqual([told(first.text), told(again.text), first.parts], [["detail of launch (said once)"], [], ["launch"]], "told in the answer to the first call that has it, once");
	const bad = (await (await tool()).call({ scene: { ...scene, props: [{ id: "r", line: { length: 1, thick: 0.02 }, at: [0, 0.02, 1] }] }, spec: { a: [[0, "nosuchverb"]] } }));
	assert.deepEqual([bad.status, told(bad.text)], ["rejected", ["detail of line (said once)"]], "a rejected call that has the thing is told it too");
	const late = (await tool()); (await late.call({ scene, spec: { a: [[0, "idle"]] } }));
	const off = (await late.call({ edit: { a: [[200, "launch", { to: [0, 1] }]] } })), on = (await late.call({ edit: { a: [[20, "launch", { to: [0, 1] }], [60, "idle"]] } }));
	assert.deepEqual([off.status, told(off.text), off.parts, JSON.stringify(off.spec), told(on.text)], ["rejected", ["detail of launch (said once)"], ["launch"], JSON.stringify({ a: [[0, "idle"]] }), []], "an edit that is rejected and not kept is told the detail of the word it used, once");
	console.log("PASS on use: each rare word keeps its line, its detail comes once with the first call that has it, a rejected one too");
}

{ // 1b. with the request when the Studio scene or the kept motion has it; the system prompt is one text for every scene
	const rope = { id: "rope", line: { length: 2, thick: 0.02 }, at: [-1, 0.02, 1] }, scene = { frames: 48, characters: [{ id: "a", at: [0, 0], heading: 0 }], props: [rope] };
	const calls = [{ scene, spec: { a: [[0, "idle"]] }, report: "Stands.", missing: "none" }, { look: { view: "side" }, report: "Stands.", missing: "none" }];
	const plain = await scripted(calls, { request: "she stands" }), given = await scripted(calls, { request: "she stands", studio: { characters: scene.characters, props: [rope] } });
	const userText = r => r.requests[0].messages[0].content.filter?.(b => b.type === "text").map(b => b.text).join("") ?? r.requests[0].messages[0].content;
	assert.equal(JSON.stringify(plain.requests[0].system), JSON.stringify(given.requests[0].system), "the system prompt does not follow the scene: its cached prefix is shared");
	assert.ok(userText(given).includes("The manual's detail of the words your scene or your last motion has (said once):\ndetail of line (said once): "), "told after the request");
	assert.deepEqual([given.record.parts, plain.record.parts], [[{ name: "line", at: "request" }], [{ name: "line", at: 1 }]]);
	assert.deepEqual([told(given.record.calls.shots[0].text), told(plain.record.calls.shots[0].text)], [[], ["detail of line (said once)"]], "not told again in the answer");
	assert.equal(given.record.prompt.detailChars, userText(given).length - "she stands".length);
	console.log(`PASS with the request: a scene that has a line reads its detail with the request (${given.record.prompt.detailChars} characters), the system prompt the same`);
}

{ // 2. said once, then what changed
	const scene = { frames: 160, characters: [{ id: "a", at: [0, 0], heading: 0 }], props: [] }, spec = { a: [[0, "idle"], [10, "walk", { to: [0, 2] }], [90, "kneel", {}], [130, "stand", {}]] };
	const t = (await tool()), one = (await t.call({ scene, spec })), look = (await t.call({ look: { view: "side" } })), edit = (await t.call({ edit: { a: [[150, "turn", { heading: 40 }]] } }));
	const walk = /^- (a f10-\d+ walk): /m.exec(one.text)[1], mark = `\n(travel as in the answer to motion 1: ${walk})\n`;
	assert.ok(look.text.includes(mark), "a line that is the same is named by its label and the call that told it");
	assert.match(look.text, /\n\(state table as in the answer to motion 1: f0(; f\d+)+\)\n/);
	assert.ok(one.text.includes("travel (what each stretch of walk") && !look.text.includes("travel (what each stretch of walk"), "told whole once");
	assert.ok(edit.text.includes(mark), "a line hushed twice names the call that told it whole");
	assert.ok(look.hushed.chars > 0 && one.hushed.chars === 0);
	const other = (await t.call({ edit: { a: [[10, "walk", { to: [0, 2.4] }]] } }));
	assert.ok(other.text.includes("travel (what each stretch of walk") && /\n- a f10-\d+ walk: 2\.4\d m/.test(other.text) && !other.text.includes("(travel as in"), "a line that changed is told whole, under its title");
	for (const r of [one, look, edit, other]) assert.ok((r.told ?? []).filter(row => !row.quiet && !row.unlisted).every(row => r.text.includes(row.line)), "every row told is in the text: rows are not hushed");
	// a mark stands for the lines it names and no other: every line an answer leaves out is, byte for byte, in the answer its mark names
	const whole = async (scene, spec, calls) => { const d = dir(), plain = await createCompileTool({ name: "whole", outDir: d, clipFile: join(d, "clip.json"), variant: "studio" }), texts = [(await plain.call({ scene, spec })).text, ...await (async () => { const out = []; for (const c of calls) out.push((await plain.call(c)).text); return out; })()]; return texts; };
	const two = { frames: 160, characters: [{ id: "a", at: [0, 0], heading: 0 }], props: [] }, twoSpec = { a: [[0, "idle"], [10, "walk", { to: [0, 1] }], [60, "idle"], [90, "walk", { to: [0, 2] }], [140, "idle"]] };
	const [first, cut] = await whole(two, twoSpec, [{ edit: { a: [[90, "walk", null]] } }]);
	const stays = /^- (a f10-\d+ walk): /m.exec(first)[1];
	assert.equal((first.match(/^- a f\d+-\d+ walk: /gm) ?? []).length, 2);
	assert.ok(cut.includes(`(travel as in the answer to motion 1: ${stays})`) && !/f90-\d+ walk/.test(cut), "after one of two stretches went, the mark names the one that stays");
	// a line with its indented lines is one entry: two lines of the scene keep their own
	const ropes = { frames: 96, characters: [{ id: "a", at: [0, 0], heading: 0 }], props: [{ id: "r1", line: { length: 2, thick: 0.02 }, at: [-1, 0.02, 1] }, { id: "r2", line: { length: 2, thick: 0.02 }, at: [1, 0.02, 1] }, { id: "post", size: [0.1, 1, 0.1], at: [0, 0.5, 1.5] }] };
	const tied = to => [[0, "tie", { at: 0, to: { on: "post", at: [0, 0.4, 0] } }], [0, "tie", { at: 2, to: { world: to } }]];
	const [, moved] = await whole(ropes, { a: [[0, "idle"]], r1: tied([-2, 0.5, 1.5]), r2: tied([2, 0.5, 1.5]) }, [{ edit: { r2: [[0, "tie", null], ...tied([2, 0.9, 1.5])] } }]);
	const at = moved.split("\n"), r2 = at.findIndex(l => l.startsWith("- r2: "));
	assert.ok(r2 > 0 && at[r2 + 1].startsWith("  - f0-") && moved.includes("(lines as in the answer to motion 1: r1)") && !at.some(l => l.startsWith("- r1: ")), "the line that changed is told whole with its own lines, the other named");
	console.log(`PASS said once: ${look.hushed.chars} characters not repeated in a look, ${edit.hushed.chars} in an edit; a changed line told whole; a mark names each line it stands for`);
}

{ // 3. the report's fields: record and runMotion
	const scene = { frames: 72, characters: [{ id: "c1", at: [0, 0], heading: 0 }], props: [] }, spec = { c1: [[0, "idle"], [10, "walk", { to: [0, 1] }]] };
	const DESCRIBE = { characters: [{ id: "c1", model: "x-bot-tpose", x: 0, z: 0, rot: 0, scale: 1 }], objects: [] };
	const motion = async (calls, extra = {}) => {
		const provider = await scriptedProvider({ calls, report: "He walks.\nMissing: the hands" });
		Object.assign(process.env, { CLIPROXY_BASE_URL: provider.base, CLIPROXY_API_KEY: "test-key" });
		let record = null, installs = 0, describes = 0;
		try {
			const done = await runMotion({ words: "he walks", memoryKey: `m${k++}`, hub: { command: async (_, args) => { if (args?.parts) describes++; return DESCRIBE; } }, workspaceHandle: "ws", env: process.env, invoke: async action => ({ receiptId: action, authored: true }), ...extra,
				deps: { studioScene, readClip: file => JSON.parse(readFileSync(file, "utf8")), runScene: async o => (record = await runScene({ compileTool: kernelTool(), ...o, outDir: dir() })), installClip: async () => { installs++; return { characterIds: ["c1"], objectIds: [], switched: [], ok: true }; } } });
			return { done, record, installs, describes };
		} finally { provider.close(); }
	};
	const out = await motion([{ scene, spec }, { edit: { c1: [[50, "turn", { heading: 20 }]] }, report: "He walks and turns.", missing: "the hands", install: false }]);
	assert.deepEqual([out.record.missing, out.record.install, out.record.fields], ["the hands", false, { via: "report call", given: ["missing", "install"], fromText: [] }]);
	assert.deepEqual([out.done.missing, out.done.fields, out.done.installed, out.installs], ["the hands", { via: "report call", given: ["missing", "install"], fromText: [], install: false }, false, 0]);
	assert.match(out.done.notInstalled, /\(install: false\)\.$/);
	assert.deepEqual([out.record.report, out.done.report], ["He walks and turns.", "He walks and turns.\nMissing: the hands"], "the report its readers get ends with the Missing line, from the field as written; the record keeps the text");
	const bare = await motion([{ scene, spec }, { edit: { c1: [[50, "turn", { heading: 20 }]] }, report: "He walks and turns." }]);
	assert.deepEqual([bare.done.missing, bare.done.report, bare.done.fields, bare.done.installed], [null, "He walks and turns.", { via: "report call", given: [], fromText: [], install: null }, true], "a field left out is not made up: no missing, no Missing line, installed");
	// the text's own lines are read where the call left the field out, as before the fields; a field given decides against them
	const left = await motion([{ scene, spec }, { edit: { c1: [[50, "turn", { heading: 20 }]] }, report: "He walks and turns.\nInstall: no\nMissing: none" }]);
	assert.deepEqual([left.done.missing, left.done.fields.given, left.done.fields.fromText, left.done.installed, left.installs], ["none", [], ["missing", "install"], false, 0], "a report that says Install: no in its text and leaves the field out is not installed");
	assert.match(left.done.notInstalled, /\(Install: no\)\.$/);
	const against = await motion([{ scene, spec }, { edit: { c1: [[50, "turn", { heading: 20 }]] }, report: "He walks and turns.\nInstall: no\nMissing: none", missing: "the hands", install: true }]);
	assert.deepEqual([against.done.missing, against.done.fields.given, against.done.fields.fromText, against.done.installed, against.done.report], ["the hands", ["missing", "install"], [], true, "He walks and turns.\nInstall: no\nMissing: none"], "a field given decides; the text reaches its readers as written");
	const text = await motion([{ scene, spec }]);
	assert.deepEqual([text.done.missing, text.done.fields.via, text.done.installed], ["the hands", "text", true], "a run that ends on a text: its Missing line, as before the fields");
	assert.equal(text.record.counts.compiles, 1);
	console.log("PASS fields: missing and install of the report's call reach runMotion's answer; one left out stays null; a text ending as before");

	// 4. a heard change count: an unchanged Studio is read once
	const calls = [{ scene, spec }, { look: { view: "side" } }, { edit: { c1: [[50, "turn", { heading: 20 }]] }, report: "He turns.", missing: "none" }];
	const heard = await motion(calls, { studioEdits: () => 7 }), unheard = await motion(calls);
	assert.deepEqual([heard.record.reshape.ok, heard.record.reshape.unchanged, unheard.record.reshape.ok, unheard.record.reshape.unchanged], [1, 2, 3, 0]);
	assert.deepEqual([heard.describes, unheard.describes], [2, 4], "the run's first read and one before the compiles, against one before each compile");
	let edits = 0;
	const moving = await motion(calls, { studioEdits: () => edits++ });
	assert.equal(moving.record.reshape.ok, 3, "a change heard before each compile: each reads");
	console.log("PASS reads: with a heard change count the Studio is read again only after a change");
}

{ // 4b. the kept motion's baseline is compiled while the first answer is written, and its marks are the same
	const scene = { frames: 240, characters: [{ id: "a", at: [0, 0], heading: 0 }], props: [] }, spec = { a: [[0, "idle"], [24, "walk", { to: [0, 3] }], [200, "idle"]] };
	const calls = [{ edit: { a: [[150, "pose", { bow: 15, over: 10 }]] }, report: "He bows.", missing: "none" }, { look: { view: "side" }, report: "He bows.", missing: "none" }];
	const { record, requests } = await scripted(calls, { request: "he bows", kept: { scene, spec } }, slowly), atOnce = await scripted(calls, { request: "he bows", kept: { scene, spec } });
	assert.equal(record.calls.shots[0].baseline.at, "ahead", "compiled while the first answer is written");
	assert.ok(record.counts.baselineAhead && record.counts.baselineMs > 0);
	assert.deepEqual([atOnce.record.calls.shots[0].baseline.at, atOnce.record.counts.baselineAhead], ["call 1", false], "an answer that comes at once leaves no time: compiled in the call, as before");
	assert.equal(atOnce.record.calls.shots[0].text.replace(/build [\d.]+ ms/, ""), record.calls.shots[0].text.replace(/build [\d.]+ ms/, ""), "the same answer either way");
	assert.equal(requests.length, 2);
	const d = dir(), t = await createCompileTool({ name: "kept", outDir: d, clipFile: join(d, "clip.json"), variant: "studio", kept: { scene, spec } }), u = await createCompileTool({ name: "kept2", outDir: dir(), clipFile: join(dir(), "clip.json"), variant: "studio", kept: { scene, spec } });
	await t.prepare();
	const a = (await t.call({ edit: { a: [[150, "pose", { bow: 15, over: 10 }]] } })).text.replace(/build [\d.]+ ms/, ""), b = (await u.call({ edit: { a: [[150, "pose", { bow: 15, over: 10 }]] } })).text.replace(/build [\d.]+ ms/, "");
	assert.equal(a, b, "the same answer with the baseline compiled ahead or in the call");
	console.log(`PASS baseline: compiled ahead (${record.counts.baselineMs} ms), the first changing call answers the same`);
}

{ // 5. counts in the record
	const scene = { frames: 48, characters: [{ id: "a", at: [0, 0], heading: 0 }], props: [] };
	const { record } = await scripted([{ scene, spec: { a: [[0, "idle"]] } }, { look: { view: "side" } }, { spec: { a: [[0, "idle"]] } }, { edit: { a: [[0, "nosuchverb"]] } }, { look: { view: "top" }, report: "Stands.", missing: "none" }], { request: "she stands" });
	const c = record.counts;
	assert.deepEqual([c.shots, c.compiles, c.lookOnly, c.wholeSpecs, c.rejected, c.redundant, c.mistakes], [5, 4, 1, 2, 1, record.unnecessary.redundant, 1]);
	assert.ok(c.hushedChars > 0 && c.answerChars > 0);
	assert.ok(OFF.includes("tops"));
	console.log(`PASS counts: ${JSON.stringify(c).length} characters of counts in run.json`);
}
await closeKernel();
