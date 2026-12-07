#!/usr/bin/env node
// A human project's agent on the native scene kernel (bin/agent/human-kernel-tools.mjs, human-kernel-motion.mjs,
// human-kernel-install.mjs, box-headless.mjs --form human): the motion an eval asks is made in Node by the motion flow
// (motion-run.mjs runMotion) with a hand-written spec in place of the writer's model, and installed into the kernel's
// document with the Studio's own record functions. The installed document equals the fixture the base's install made
// (native/kernel/fixtures-human) up to ids and takeIds; the eval's answer is the kernel's; a headless turn with a scripted
// model writes the document, a video and the logs a harness reads, with no browser.
// Needs the release build of native/kernel and ffmpeg / ffprobe, as test/lowvis/verify-box-kernel.mjs; without them only
// the spec check runs and the file says which checks did not run (COZYCLAY_KERNEL_TEST=required makes that a failure).
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { kernelBinary, startKernel } from "../../bin/agent/kernel-process.mjs";
import { BOX_KERNEL_SPEC, HUMAN_KERNEL_SPEC } from "../../bin/agent/box-script-spec.mjs";

process.env.COZYCLAY_FIGURE = "cube";
const HERE = dirname(fileURLToPath(import.meta.url)), FIX = join(HERE, "../../native/kernel/fixtures-human");
const missing = [kernelBinary() ? null : "the native kernel is not built (npm run build:kernel)", ...["ffmpeg", "ffprobe"].map(tool => (spawnSync(tool, ["-version"]).status === 0 ? null : `${tool} is not installed`))].filter(Boolean);
const textOf = r => r.content.filter(c => c.type === "text").map(c => c.text).join("\n");
const sceneOf = doc => doc.scenes.scenes.find(s => s.id === doc.scenes.activeSceneId) ?? doc.scenes.scenes[0];

// --- the spec: the box kernel's text where the language is the same; no box people, no per-motion words ---
{
	for (const gone of ["pin(", "sit | lie", "box person", "Standing is 1.7 m tall"]) assert.equal(HUMAN_KERNEL_SPEC.includes(gone), false, `${gone} is not in a human project's language`);
	for (const word of ["person(at=(x, z), face=deg, color=, scale=s)", "m = motion(", "timeline(frames)", "part(shape,"]) assert.ok(HUMAN_KERNEL_SPEC.includes(word), word);
	const shared = t => t.split("\n").filter(l => /^(Scene script|  name = expr|  k = 2\.5|  expr \| op|  del\(name\)|Camera|  shot\(|Queries|Tools|  inspect|  tx\(|  render\()/.test(l));
	assert.deepEqual(shared(HUMAN_KERNEL_SPEC), shared(BOX_KERNEL_SPEC), "the lines of the language both forms share are word for word the box kernel's");
	assert.ok(HUMAN_KERNEL_SPEC.split(/\s+/).length < 900, "a spec, not a manual");
	console.log("PASS the human spec keeps the shared lines of the box kernel's spec and names the words of a human project");
}

if (missing.length) {
	console.log(`SKIP 3 of 4 checks did not run (the install against the fixtures, the eval answers, the headless turn): ${missing.join("; ")}`);
	process.exit(process.env.COZYCLAY_KERNEL_TEST === "required" ? 1 : 0);
}

// A motion writer that writes the fixture's hand-written spec (runMotion's deps.runScene): the same engine, the same
// install, the writer's model left out. Its scene is the one the flow tells the writer, with the fixture's ids put on it.
const { buildClip } = await import("../../src/lowvis/engine-simple/engine.js");
const { withFigure } = await import("../../src/lowvis/engine-simple/parts.js");
const { serializeClip } = await import("../../src/lowvis/clip.js");
const { lookBody } = await import("../../src/lowvis/studio/figure.js");
const handWriter = (name, { seen = [] } = {}) => {
	const fixture = JSON.parse(readFileSync(join(FIX, `${name}.motion.json`), "utf8")), dir = mkdtempSync(join(tmpdir(), "human-writer-"));
	const deps = async () => {
		const real = await Promise.all([import("../../src/lowvis/studio/install.js"), import("../../src/lowvis/studio/scene.js"), import("../../src/lowvis/studio/attach.js"), import("../../src/lowvis/pi/shapes.mjs")]);
		return { installClip: real[0].installClip, addStandIn: real[0].addStandIn, standInOf: real[0].standInOf, placeSetLater: real[0].placeSetLater, studioScene: real[1].studioScene, eulerXYZ: real[2].eulerXYZ, sceneShapes: real[3].sceneShapes, readClip: file => JSON.parse(readFileSync(file, "utf8")),
			runScene: async ({ name: run, request, studio }) => {
				seen.push({ request, studio });
				// the fixture's character ids are the ones the flow tells its own rows under, in order
				const ids = new Map(fixture.scene.characters.map((c, i) => [c.id, studio.characters[i]?.id ?? c.id]));
				const swap = text => [...ids].reduce((t, [a, b]) => t.replaceAll(`"${a}"`, `"${b}"`), text);
				const scene = JSON.parse(swap(JSON.stringify(fixture.scene))), spec = JSON.parse(swap(JSON.stringify(fixture.spec)));
				const figured = withFigure(structuredClone(scene), spec, "cube"), world = { ...figured, characters: figured.characters.map(c => ({ ...c, scale: (c.scale ?? 1) * lookBody("cube") })) };
				const clip = buildClip(structuredClone({ ...spec, demo: run }), world).clip, file = join(dir, `${run}.json`);
				writeFileSync(file, serializeClip(clip));
				return { final: { clip: file, scene, spec, frames: clip.frameCount }, report: "Made: the hand-written motion.\nMissing: none", missing: "none", wallMs: 5, compiles: 1, finished: true, calls: { shots: [{ n: 1, status: "ok" }] } };
			} };
	};
	return { deps, dir };
};

// --- the install against the fixtures: the kernel's document after the motion equals the base's, up to ids ---
const { createHumanKernelTools } = await import("../../bin/agent/human-kernel-tools.mjs");
const strip = (value, drop) => JSON.parse(JSON.stringify(value, (k, v) => (drop.has(k) ? undefined : v)));
for (const { name, script, set } of [
	{ name: "h02-walk", script: "timeline(168)\npost = box(0.2, 1.2, 0.2, at=(0, 0.33))\nana = person(at=(-1.5, 0), face=90)\nm1 = motion(\"walks past the post and turns\", who=[ana])", set: ["post"] },
	{ name: "h03-sit", script: "timeline(216)\nbench = box(1.2, 0.45, 0.4, at=(0, 1.6), color=\"#8a6f4d\")\nwall = box(3, 2.2, 0.15, at=(0, 2.4))\nana = person(at=(0, 0), face=0)\nm1 = motion(\"walks to the bench and sits\")", set: ["bench", "wall"] },
	{ name: "h04-two", script: "timeline(192)\ncrate = box(0.4, 0.4, 0.4, at=(1, 0.9))\nana = person(at=(0, 0), face=90)\nm1 = motion(\"carries a block to a second person\", who=[ana])", set: ["crate"] },
]) {
	const kernel = startKernel(), seen = [];
	await kernel.call("new", "s", { form: "human" });
	const writer = handWriter(name, { seen }), answers = [];
	const [evalTool, inspectTool, txTool] = createHumanKernelTools({ kernel, session: "s", words: () => "the user's words", figure: "cube", deps: await writer.deps(), onAnswer: a => answers.push(a) });
	const r = await evalTool.execute("e1", { code: script });
	const text = textOf(r);
	assert.match(text, /^ok: /);
	assert.match(text, /^asked: m1 \(motion-k1\)/m, "the eval's own answer names the ask as not made yet");
	assert.match(text, new RegExp(`^motion m1 installed: \\d+ frames on ana`, "m"), text);
	assert.match(text, /^Made: the hand-written motion\.$/m);
	assert.deepEqual(answers.map(a => a.method), ["eval", "fulfil"]);
	// the run's sign: the kernel's answer of a human project's eval names its form right after its revision
	assert.match(JSON.stringify(answers[0].answer), /^\{"revision":\d+,"form":"human"/);
	assert.match(JSON.stringify(answers[1].answer), /"took":\[/, "the fulfil answer carries the ask with the takes it set");
	// the writer's first message: the base's request over the same scene, the ask's words as the agent's note
	assert.match(seen[0].request, /the user's words/);
	assert.ok(seen[0].request.includes(JSON.parse(script.split("\n").at(-1).match(/motion\((".*?")/)[1])), "the ask's words reach the writer as the note");
	// every fact line of the motion's answer is a fact the kernel measures on the document now
	const measured = await kernel.call("measure", "s", {});
	const after = text.slice(text.indexOf("motion m1 installed")).split("\n").slice(1).filter(l => /^ana f\d/.test(l));
	assert.ok(after.length > 0);
	for (const line of after) assert.ok(measured.facts.some(f => line.endsWith(f.text)), `the line "${line}" is a measured fact`);

	// the document: the fixture's records, up to ids, names, takeIds and the motion run's name
	const doc = (await kernel.call("doc", "s", {})).document, fixture = JSON.parse(readFileSync(join(FIX, `${name}.cclayproject`), "utf8"));
	const mine = sceneOf(doc), theirs = sceneOf(fixture);
	assert.equal(mine.shotDocument.frameCount, theirs.shotDocument.frameCount);
	const drop = new Set(["id", "takeId", "name", "characterId", "savedAt", "given", "ties", "as", "prop", "motion"]);
	const rows = list => list.map(row => strip(row, drop));
	assert.equal(mine.stage.characters.length, theirs.stage.characters.length);
	for (let i = 0; i < theirs.stage.characters.length; i++) {
		const a = mine.stage.characters[i], b = theirs.stage.characters[i];
		// the track byte for byte; an object track is keyed by its object's id, so the tracks are compared in order
		const track = raw => JSON.stringify({ ...raw, objects: Object.values(raw.objects ?? {}) });
		assert.ok(track(a.motionTake.spec.raw) === track(b.motionTake.spec.raw), `${name}: character ${i}: the take's track is the base install's, byte for byte`);
		// the row without its take, and the take but for what names ids or the run: the scene a save keeps (keyed by object
		// id), the label (the agent's note here, the fixture's name there), the writer's scene and spec (keyed by the ids the
		// writer was told) and the report the run left (lowvis.left)
		const { motionTake: ta, ...ra } = a, { motionTake: tb, ...rb } = b;
		assert.deepEqual(rows([ra])[0], rows([rb])[0], `${name}: character ${i}: the row is the base install's up to ids`);
		const take = t => strip({ ...t, scene: undefined, spec: { ...t.spec, label: undefined, raw: undefined, lowvis: { ...t.spec.lowvis, scene: undefined, spec: undefined, left: undefined } } }, drop);
		assert.deepEqual(take(ta), take(tb), `${name}: character ${i}: the take is the base install's up to ids`);
		assert.equal(JSON.stringify(Object.values(ta.spec.lowvis.spec)).replaceAll("\"character_k1\"", "\"char_h1\""), JSON.stringify(Object.values(tb.spec.lowvis.spec)), "the writer's spec, its ids aside");
		assert.equal(a.motionTake.takeId, `take-motion-k1-${a.id}`);
	}
	const objects = rows(mine.objects.filter(o => !set.includes(o.name))), base = rows(theirs.objects.filter(o => !set.includes(o.name)));
	assert.deepEqual(objects, base, `${name}: the objects the install added or moved are the base install's up to ids`);
	assert.deepEqual(rows(mine.objects.filter(o => set.includes(o.name))).map(o => strip(o, new Set(["recipe"]))), rows(theirs.objects.filter(o => set.includes(o.name))).map(o => strip(o, new Set(["recipe"]))), `${name}: the set the script built is the fixture's set`);
	// one undo takes the motion back, ask and all
	assert.match(textOf(await txTool.execute("t1", { action: "undo" })), /^undone: motion \| /);
	assert.equal(sceneOf((await kernel.call("doc", "s", {})).document).stage.characters.filter(c => c.motionTake).length, 0);
	assert.match(textOf(await inspectTool.execute("i1", {})), /^m1 = motion\(.*# motion-k1 asked, not made yet$/m);
	await kernel.close();
	rmSync(writer.dir, { recursive: true, force: true });
}
console.log("PASS the install from the kernel's document equals the base install's fixture (h02, h03, h04) up to ids; the answers are the kernel's; undo takes the motion back");

// --- a motion that is not made: answered not installed with the reason, no record written ---
{
	const kernel = startKernel();
	await kernel.call("new", "s", { form: "human" });
	const deps = { ...(await handWriter("h02-walk").deps()), runScene: async () => ({ final: null, report: "Made: nothing.\nMissing: the whole motion", missing: "the whole motion", wallMs: 1, compiles: 0, finished: true }) };
	const [evalTool] = createHumanKernelTools({ kernel, session: "s", words: () => "w", figure: "cube", deps });
	const text = textOf(await evalTool.execute("e1", { code: "ana = person(at=(0, 0))\nm1 = motion(\"flies\")" }));
	assert.match(text, /^motion m1 not installed: /m);
	assert.equal(text.includes("motion m1 installed"), false, "nothing says the motion exists");
	assert.equal(sceneOf((await kernel.call("doc", "s", {})).document).stage.characters[0].motionTake, null);
	const again = textOf(await evalTool.execute("e2", { code: "m1 = motion(\"flies\")" }));
	assert.match(again, /m1 \(motion-k1\): not installed: .*; the same request again asks nothing new/);
	await kernel.close();
	console.log("PASS a motion the writer did not make is answered not installed, with no record and no claim");
}

// --- parts of other shapes: the Studio's own recipe functions make the record (prepare, then eval with the recipes) ---
{
	const { normalizeSculptRecipeKeeping } = await import("../../src/sculpt-recipe-partial.js");
	const { sculptStandingBox } = await import("../../src/sculpt-recipe.js");
	const kernel = startKernel();
	await kernel.call("new", "s", { form: "human" });
	const [evalTool] = createHumanKernelTools({ kernel, session: "s", words: () => "w", figure: "cube" });
	const text = textOf(await evalTool.execute("e1", { code: "lamp = [part(cylinder, size=(0.3, 0.05, 0.3)), part(cylinder, size=(0.04, 1.4, 0.04), at=(0, 0.05, 0))]\nlamp2 = lamp | at(2, 0)" }));
	assert.match(text, /^ok: \+lamp \+lamp2 \| 2 things \(4 parts\)/);
	const row = sceneOf((await kernel.call("doc", "s", {})).document).objects[0];
	const { recipes } = await kernel.call("prepare", "s", { script: "lamp = [part(cylinder, size=(0.3, 0.05, 0.3)), part(cylinder, size=(0.04, 1.4, 0.04), at=(0, 0.05, 0))]" });
	const studio = normalizeSculptRecipeKeeping(recipes[0].recipe);
	assert.deepEqual(row.recipe, studio.recipe, "the record holds the recipe the Studio's function answers");
	assert.deepEqual({ footprint: row.footprint, height: row.height }, sculptStandingBox(studio.recipe));
	// a refused recipe is the eval's error at the thing's line, with the Studio's sentence; nothing is written
	const bad = textOf(await evalTool.execute("e2", { code: "ok = box(1, 1, 1)\nbad = part(cylinder, size=(0.3, 0.3, 0.3), taper=7)" }));
	assert.match(bad, /^error line 2: bad: Recipe refused at /);
	assert.equal(sceneOf((await kernel.call("doc", "s", {})).document).objects.length, 2);
	await kernel.close();
	console.log("PASS a thing of other shapes gets the recipe, footprint and height the Studio's own functions give; a refused recipe is the line's error");
}

// --- a headless human turn: a scripted model, the hand-written writer, no browser ---
{
	const { createFakeModel } = await import("../fixtures/fake-model.mjs");
	const { runHeadless } = await import("../../bin/agent/box-headless.mjs");
	const dir = mkdtempSync(join(tmpdir(), "human-headless-"));
	process.env.COZYCLAY_CONFIG_DIR = join(dir, "config");
	const fake = createFakeModel(), writer = handWriter("h02-walk");
	fake.script([
		{ type: "toolCall", name: "eval", arguments: { code: "timeline(168)\npost = box(0.2, 1.2, 0.2, at=(0, 0.33))\nana = person(at=(-1.5, 0), face=90)\nm1 = motion(\"walks past the post\", who=[ana])\nwide = shot(0, 168, subjects=[ana], size=wide)" }, id: "e1" },
		["Made the walk."],
	]);
	const probe = file => spawnSync("ffprobe", ["-v", "error", "-count_frames", "-select_streams", "v:0", "-show_entries", "stream=nb_read_frames,width,height", "-of", "csv=p=0", file], { encoding: "utf8" }).stdout.trim();
	const { code, result } = await runHeadless({ text: "a person walks past a post", model: "faux/scripted", out: join(dir, "out"), size: "320x180", form: "human", runner: { models: fake.models, fauxProvider: fake }, deps: await writer.deps() });
	assert.equal(code, 0, result.error ?? "");
	assert.equal(result.form, "human");
	assert.equal(result.video_way, "kernel");
	assert.deepEqual(result.motions.map(m => [m.ask, m.installed]), [["motion-k1", true]]);
	assert.equal(probe(result.video), "320,180,168");
	const doc = JSON.parse(readFileSync(result.project, "utf8")), scene = sceneOf(doc);
	assert.equal(doc.form, "human");
	assert.equal(scene.stage.figureBody, 0.943);
	assert.equal(scene.stage.characters.filter(c => c.motionTake?.spec?.raw).length, 1);
	const logged = readFileSync(join(dir, "out", "kernel-answers.jsonl"), "utf8").trim().split("\n").map(l => JSON.parse(l));
	assert.deepEqual(logged.map(l => l.method), ["eval", "fulfil"]);
	assert.match(logged[0].answer, /^\{"revision":\d+,"form":"human"/);
	const rows = readFileSync(join(dir, "config", "agent-sessions", result.session.files.find(f => f.endsWith(".jsonl"))), "utf8").split("\n").filter(Boolean).map(l => JSON.parse(l));
	const evalAnswer = rows.find(r => r.message?.role === "toolResult" && r.message.toolName === "eval").message.content.find(c => c.type === "text").text;
	assert.match(evalAnswer, /^motion m1 installed: 168 frames on ana/m);
	assert.match(evalAnswer, /^reframed wide: /m, "the shot framed from its subject is framed again on the installed body");
	assert.ok(rows.find(r => r.message?.role === "user").message.content.some(c => (c.text ?? "").includes("\"form\":\"human\"")), "the turn's context names the human form");
	rmSync(dir, { recursive: true, force: true });
	rmSync(writer.dir, { recursive: true, force: true });
	console.log("PASS a headless human turn with a scripted model: no browser; the document with the installed take, a kernel-drawn video, the kernel's answers logged as the step log reads them");
}
