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
import { BOX_KERNEL_SPEC, HUMAN_KERNEL_SPEC, MOVING_HUMAN_LINES } from "../../bin/agent/box-script-spec.mjs";

process.env.COZYCLAY_FIGURE = "cube";
const HERE = dirname(fileURLToPath(import.meta.url)), FIX = join(HERE, "../../native/kernel/fixtures-human");
const missing = [kernelBinary() ? null : "the native kernel is not built (npm run build:kernel)", ...["ffmpeg", "ffprobe"].map(tool => (spawnSync(tool, ["-version"]).status === 0 ? null : `${tool} is not installed`))].filter(Boolean);
const textOf = r => r.content.filter(c => c.type === "text").map(c => c.text).join("\n");
const sceneOf = doc => doc.scenes.scenes.find(s => s.id === doc.scenes.activeSceneId) ?? doc.scenes.scenes[0];

// --- the spec: the box kernel's text where the language is the same; no box people, no per-motion words ---
{
	// a person's pins are gone; a thing's pins (CONTRACT.md 20) are a thing's word
	for (const gone of ["| pin(frame, (x, z) or a thing, posture", "sit | lie", "box person", "Standing is 1.7 m tall"]) assert.equal(HUMAN_KERNEL_SPEC.includes(gone), false, `${gone} is not in a human project's language`);
	for (const word of ["person(at=(x, z), face=deg, color=, scale=s)", "m = motion(", "timeline(frames)", "part(shape,"]) assert.ok(HUMAN_KERNEL_SPEC.includes(word), word);
	const shared = t => t.split("\n").filter(l => /^(Scene script|  name = expr|  k = 2\.5|  expr \| op|  del\(name\)|Camera|  shot\(|Queries|Tools|  inspect|  tx\(|  render\()/.test(l));
	assert.deepEqual(shared(HUMAN_KERNEL_SPEC), shared(BOX_KERNEL_SPEC), "the lines of the language both forms share are word for word the box kernel's");
	assert.ok(HUMAN_KERNEL_SPEC.split(/\s+/).length - MOVING_HUMAN_LINES.split(/\s+/).length < 900, "a spec, not a manual");
	console.log("PASS the human spec keeps the shared lines of the box kernel's spec and names the words of a human project");
}

if (missing.length) {
	console.log(`SKIP 8 of 9 checks did not run (the install against the fixtures, the eval answers, the headless turn): ${missing.join("; ")}`);
	process.exit(process.env.COZYCLAY_KERNEL_TEST === "required" ? 1 : 0);
}

// A motion writer that writes the fixture's hand-written spec (runMotion's deps.runScene): the same engine, the same
// install, the writer's model left out. Its scene is the one the flow tells the writer, with the fixture's ids put on it.
const { buildClip } = await import("../../src/lowvis/engine-simple/engine.js");
const { withFigure } = await import("../../src/lowvis/engine-simple/parts.js");
const { serializeClip } = await import("../../src/lowvis/clip.js");
const { lookBody } = await import("../../src/lowvis/studio/figure.js");
const handWriter = (name, { seen = [], edit = null } = {}) => {
	const fixture = JSON.parse(readFileSync(join(FIX, `${name}.motion.json`), "utf8")), dir = mkdtempSync(join(tmpdir(), "human-writer-"));
	const deps = async () => {
		const real = await Promise.all([import("../../src/lowvis/studio/install.js"), import("../../src/lowvis/studio/scene.js"), import("../../src/lowvis/studio/attach.js"), import("../../src/lowvis/pi/shapes.mjs")]);
		return { installClip: real[0].installClip, addStandIn: real[0].addStandIn, standInOf: real[0].standInOf, placeSetLater: real[0].placeSetLater, studioScene: real[1].studioScene, eulerXYZ: real[2].eulerXYZ, sceneShapes: real[3].sceneShapes, readClip: file => JSON.parse(readFileSync(file, "utf8")),
			runScene: async ({ name: run, request, studio, kept = null }) => {
				seen.push({ request, studio, kept });
				// the fixture's character ids are the ones the flow tells its own rows under, in order
				const ids = new Map(fixture.scene.characters.map((c, i) => [c.id, studio.characters[i]?.id ?? c.id]));
				const swap = text => [...ids].reduce((t, [a, b]) => t.replaceAll(`"${a}"`, `"${b}"`), text);
				const scene = JSON.parse(swap(JSON.stringify(fixture.scene))), written = JSON.parse(swap(JSON.stringify(fixture.spec))), spec = edit ? edit(written, seen.length) : written;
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
	// the note says how long the clip is (the timeline's length: these asks name no frames) and which id of the scene the script's person is
	const frames = Number(script.match(/^timeline\((\d+)\)/)[1]);
	assert.ok(seen[0].request.includes(`\nThe clip is ${frames} frames long (${Math.round(frames / 24 * 10) / 10} s at 24 fps).\nThe people this note names, by their ids in the Studio scene below: ana = ${seen[0].studio.characters[0].id}.\n`), seen[0].request.slice(0, 600));
	// the base's request, less its one sentence on what the Studio agent does after the writer, which this path does not do
	const { requestOf } = await import("../../bin/agent/motion-request.mjs");
	const { afterNote } = await import("../../bin/agent/human-kernel-motion.mjs");
	const note = seen[0].request.slice(seen[0].request.indexOf("\n", seen[0].request.indexOf("STUDIO AGENT'S NOTE")) + 1).split("\n\n")[0];
	const whole = requestOf({ words: "the user's words", wordsOf: "turn", note }, 0, seen[0].studio, null, true, true);
	assert.match(afterNote().after, /^ After you, the Studio agent gives your props a look/);
	assert.equal(seen[0].request, whole.replace(afterNote().after, ""), "the writer's request is the base's but for that sentence");
	assert.equal(seen[0].request.length, whole.length - afterNote().after.length);
	// the writer's report is told once, ending with its Missing line
	assert.equal(text.split("\n").filter(l => /^Missing: /.test(l)).length, 1, "one Missing line");
	assert.equal(text.split("\n").filter(l => l === "none").length, 0, "the Missing line's words are not told again after the report");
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
	// the ask waits again: the next eval makes it, whatever its script; del(m1) takes the ask away and the writer is not run
	const runs = seen.length;
	if (name === "h02-walk") {
		assert.match(textOf(await evalTool.execute("e2", { code: "k = 1" })), /^motion m1 installed: \d+ frames on ana/m);
		assert.equal(seen.length, runs + 1);
	} else {
		assert.match(textOf(await evalTool.execute("e2", { code: "del(m1)" })), /^m1: its ask \(motion-k1\) is removed$/m);
		assert.equal(seen.length, runs, "an ask taken away is not made");
	}
	await kernel.close();
	rmSync(writer.dir, { recursive: true, force: true });
}
console.log("PASS the install from the kernel's document equals the base install's fixture (h02, h03, h04) up to ids; the answers are the kernel's; undo takes the motion back");

// --- with the real writer, the flow runs on the same parts runMotion loads for itself (motion-run.mjs realDeps) ---
{
	const { writerDeps } = await import("../../bin/agent/human-kernel-motion.mjs");
	const own = /async function realDeps\(\) \{[\s\S]*?return \{([^}]*)\}/.exec(readFileSync(join(HERE, "../../bin/agent/motion-run.mjs"), "utf8"))[1];
	const names = own.split(",").map(part => /^\s*([A-Za-z]+)\s*(?::|$)/.exec(part)?.[1]).filter(Boolean).sort();
	assert.ok(names.length >= 6 && names.includes("runScene") && names.includes("installClip"), names.join(" "));
	assert.deepEqual(Object.keys(await writerDeps(null)).sort(), names, "the same parts, by name");
	console.log(`PASS the real writer's flow gets the ${names.length} parts runMotion loads for itself`);
}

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

// --- a motion asked again: the writer starts from the motion the person plays; the same motion again installs nothing ---
{
	const kernel = startKernel(), seen = [];
	await kernel.call("new", "s", { form: "human" });
	// the second and third time the writer ends with another turn than the fixture's
	const writer = handWriter("h02-walk", { seen, edit: (spec, call) => (call < 2 ? spec : Object.fromEntries(Object.entries(spec).map(([id, rows]) => [id, rows.map(row => (row[1] === "turn" ? [row[0], "turn", { heading: 0 }] : row))]))) });
	const [evalTool, inspectTool] = createHumanKernelTools({ kernel, session: "s", words: () => "w", figure: "cube", deps: await writer.deps() });
	const takeOf = async () => sceneOf((await kernel.call("doc", "s", {})).document).stage.characters[0].motionTake;
	assert.match(textOf(await evalTool.execute("e1", { code: "timeline(168)\npost = box(0.2, 1.2, 0.2, at=(0, 0.33))\nana = person(at=(-1.5, 0), face=90)\nm1 = motion(\"walks past the post and turns\", who=[ana])" })), /^motion m1 installed: 168 frames on ana/m);
	assert.equal(seen[0].kept, null, "a first motion starts from nothing");
	const first = await takeOf();
	const second = textOf(await evalTool.execute("e2", { code: "m1 = motion(\"turns the other way at the end\", who=[ana], frames=120)" }));
	assert.match(second, /^motion m1 installed: 168 frames on ana/m, second);
	assert.deepEqual(seen[1].kept?.spec, first.spec.lowvis.spec, "the writer's tool starts from the spec the take keeps");
	assert.match(seen[1].request, /Your last scene and spec \(the Studio plays them now\)/);
	assert.ok(seen[1].request.includes("\nThe clip is 120 frames long (5 s at 24 fps).\n"), "an ask that names frames says them");
	const next = await takeOf();
	assert.equal(next.takeId, "take-motion-k2-character-k1");
	assert.notEqual(next.spec.raw.rot, first.spec.raw.rot, "the take is the new motion's");
	assert.match(textOf(await inspectTool.execute("i1", {})), /^m1 = motion\(.*# motion-k2 installed, 168 frames$/m);
	// asked once more, the writer ends with the scene and spec that play: nothing is installed, and the take stays
	const third = textOf(await evalTool.execute("e3", { code: "m1 = motion(\"the same again\", who=[ana])" }));
	assert.match(third, /^motion m1 not installed: The motion writer ended with the scene and spec the Studio plays already: nothing new was installed\./m, third);
	assert.equal((await takeOf()).takeId, next.takeId);
	await kernel.close();
	rmSync(writer.dir, { recursive: true, force: true });
	console.log("PASS a motion asked again starts from the motion its person plays and replaces the take; the same motion again installs nothing and says so");
}

// --- two people: an ask for one tells the writer that one alone; an ask for both names each by the id the writer reads ---
{
	const kernel = startKernel(), seen = [];
	await kernel.call("new", "s", { form: "human" });
	const one = handWriter("h02-walk", { seen }), both = handWriter("h04-two", { seen });
	const cast = "timeline(192)\npost = box(0.2, 1.2, 0.2, at=(0, 0.33))\ncrate = box(0.4, 0.4, 0.4, at=(1, 0.9))\nlamp = part(cylinder, size=(0.3, 1.4, 0.3), at=(3, 0, 3))\nana = person(at=(-1.5, 0), face=90)\nbo = person(at=(2.4, 0), face=270)";
	const [evalOne] = createHumanKernelTools({ kernel, session: "s", words: () => "w", figure: "cube", deps: await one.deps() });
	const first = textOf(await evalOne.execute("e1", { code: `${cast}\nm1 = motion("ana walks past the post", who=[ana])` }));
	assert.match(first, /^motion m1 installed: 168 frames on ana \|/m);
	// the eval's answer and the motion's both list what the kernel does not measure: a line told again is told once
	assert.equal(first.split("\n").filter(l => l.startsWith("not measured: object ")).length, 1, first);
	assert.ok(first.lastIndexOf("not measured: object ") > first.indexOf("motion m1 installed"), "where the last answer tells it");
	assert.deepEqual(seen[0].studio.characters.map(c => c.id), ["character_k1"], "the writer is told the person the ask is for, and no other");
	assert.match(seen[0].request, /\nThe people this note names, by their ids in the Studio scene below: ana = character_k1\.\n/);
	let rows = sceneOf((await kernel.call("doc", "s", {})).document).stage.characters;
	assert.deepEqual(rows.map(r => Boolean(r.motionTake)), [true, false], "the person the ask left out has no take");
	const [evalBoth] = createHumanKernelTools({ kernel, session: "s", words: () => "w", figure: "cube", deps: await both.deps() });
	const text = textOf(await evalBoth.execute("e2", { code: "m2 = motion(\"ana carries a block to bo\")" }));
	assert.match(text, /^motion m2 installed: 192 frames on ana, bo \|/m, text);
	assert.deepEqual(seen[1].studio.characters.map(c => c.id), ["character_k1", "character_k2"]);
	assert.match(seen[1].request, /\nThe people this note names, by their ids in the Studio scene below: ana = character_k1, bo = character_k2\.\n/);
	rows = sceneOf((await kernel.call("doc", "s", {})).document).stage.characters;
	assert.equal(rows.length, 2, "the writer's second body is the person the script declared, not a new one");
	assert.deepEqual(rows.map(r => r.motionTake?.takeId), ["take-motion-k2-character-k1", "take-motion-k2-character-k2"]);
	assert.deepEqual([rows[1].scale, rows[1].tint], [0.9, "#8fa8c2"], "the body the writer's scene gives the second person is set on its row");
	await kernel.close();
	for (const w of [one, both]) rmSync(w.dir, { recursive: true, force: true });
	console.log("PASS two people: an ask for one tells the writer that one alone; an ask for every person names each by the id the writer reads");
}

// --- what stops a motion after the script ran is told after the eval's answer, in words that hold on this path ---
{
	const kernel = startKernel();
	await kernel.call("new", "s", { form: "human" });
	const writer = handWriter("h02-walk"), real = await writer.deps();
	// an install whose first step the kernel's editor does not write: the motion is made and not installed
	const refusing = { ...real, installClip: async (clip, run) => ({ characterIds: [], objectIds: [], switched: [], placed: {}, ok: Boolean(await run("object.sculpt", { id: "sculpt-k1", edits: [] })) }) };
	const [evalTool] = createHumanKernelTools({ kernel, session: "s", words: () => "w", figure: "cube", deps: refusing });
	const text = textOf(await evalTool.execute("e1", { code: "timeline(168)\npost = box(0.2, 1.2, 0.2, at=(0, 0.33))\nana = person(at=(-1.5, 0), face=90)\nm1 = motion(\"walks past the post\", who=[ana])" }));
	assert.match(text, /^motion m1 not installed: the motion was made, but its install was refused at object\.sculpt: UNSUPPORTED: object\.sculpt with edits is not written for the kernel's install \|/m, text);
	for (const untrue of ["motion_result", "the Studio refused"]) assert.equal(text.includes(untrue), false, `${untrue} is not a thing of this path`);
	assert.equal(sceneOf((await kernel.call("doc", "s", {})).document).stage.characters[0].motionTake, null, "a refused install writes nothing");
	// the kernel fails while a motion is answered: the eval's own answer is still told, then what stopped, and the ask waits
	const failing = { call: (method, ...rest) => (method === "fulfil" ? Promise.reject(Object.assign(new Error("the answer could not be written"), { code: "INTERNAL" })) : kernel.call(method, ...rest)) };
	const [evalFailing] = createHumanKernelTools({ kernel: failing, session: "s", words: () => "w", figure: "cube", deps: real });
	const stopped = textOf(await evalFailing.execute("e2", { code: "bo = person(at=(2, 2))\nm2 = motion(\"bo waves\", who=[bo])" }));
	assert.match(stopped, /^ok: \+bo \|/, "the script ran, and its answer says so");
	assert.match(stopped, /^not every motion ask was made: INTERNAL: the answer could not be written\. An ask not answered above still waits, and the next eval makes it\.$/m, stopped);
	assert.deepEqual((await kernel.call("asks", "s", { status: "asked" })).asks.map(a => a.id), ["motion-k2"]);
	await kernel.close();
	rmSync(writer.dir, { recursive: true, force: true });
	console.log("PASS a refused install is answered not installed with the refused action; a failure after the script ran is told after the eval's answer and the ask waits");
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
	// the writer is told such a thing by its drawn parts, measured on the Studio's own meshes of the recipe as the page
	// measures them (the base page's describe answers these two parts for this lamp); a hidden thing is not measured
	const { kernelEditor } = await import("../../bin/agent/human-kernel-install.mjs");
	const document = (await kernel.call("doc", "s", {})).document;
	const told = (await kernelEditor({ document, ask: { id: "motion-k1", who: [] }, figure: "cube" })).describe({ parts: true }).objects;
	assert.deepEqual(told[0].parts, [{ name: "b1", at: [0, 0.025, 0], size: [0.3, 0.05, 0.3] }, { name: "b2", at: [0, 0.75, 0], size: [0.04, 1.4, 0.04] }]);
	sceneOf(document).objects[1].hidden = true;
	assert.equal((await kernelEditor({ document, ask: { id: "motion-k1", who: [] }, figure: "cube" })).describe({ parts: true }).objects[1].parts, undefined);
	// a refused recipe is the eval's error at the thing's line, with the Studio's sentence; nothing is written
	const bad = textOf(await evalTool.execute("e2", { code: "ok = box(1, 1, 1)\nbad = part(cylinder, size=(0.3, 0.3, 0.3), taper=7)" }));
	assert.match(bad, /^error line 2: bad: Recipe refused at /);
	assert.equal(sceneOf((await kernel.call("doc", "s", {})).document).objects.length, 2);
	await kernel.close();
	console.log("PASS a thing of other shapes gets the recipe, footprint and height the Studio's own functions give and is told to the writer by its drawn parts; a refused recipe is the line's error");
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
