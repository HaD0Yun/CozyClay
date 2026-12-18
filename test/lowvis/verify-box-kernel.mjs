#!/usr/bin/env node
// A box project's agent on the native scene kernel (bin/agent/box-kernel-tools.mjs, box-headless.mjs): the four tools
// answer from `cozykernel serve` with no browser; every count and fact line the model reads is the kernel's own; a
// headless turn writes a project document, a video drawn by the kernel and a session log in the Studio's form.
// Needs the release build of native/kernel (npm run build:kernel) and ffmpeg / ffprobe. On a machine without them (the
// suite runs this file on every machine) only the spec check runs; the file then says which checks did not run and
// ends without failing, as the suite did before this file existed. COZYCLAY_KERNEL_TEST=required makes that a failure.
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdtempSync, readFileSync, readdirSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { kernelBinary, startKernel } from "../../bin/agent/kernel-process.mjs";
import { createBoxKernelTools, boxKernelContext, deltaFeed, spreadFrames } from "../../bin/agent/box-kernel-tools.mjs";
import { BOX_KERNEL_SPEC, BOX_SCRIPT_SPEC, MOVING_BOX_LINES } from "../../bin/agent/box-script-spec.mjs";

const missing = [kernelBinary() ? null : "the native kernel is not built (npm run build:kernel)", ...["ffmpeg", "ffprobe"].map(tool => (spawnSync(tool, ["-version"]).status === 0 ? null : `${tool} is not installed`))].filter(Boolean);
const textOf = r => r.content.filter(c => c.type === "text").map(c => c.text).join("\n");
const imageOf = r => r.content.find(c => c.type === "image");

// --- the spec: only the tool sentences change ---
{
	assert.equal(BOX_KERNEL_SPEC.includes("over=shot"), false, "over= is not offered: the kernel refuses it for box people");
	assert.match(BOX_KERNEL_SPEC, /tx\(checkpoint \| rollback \| undo \| redo \| branch \| switch \| list, name=\)/);
	assert.match(BOX_KERNEL_SPEC, /render\(view=plan \| shot \| sheet, shot=, frame=, frames=\[\.\.\.\]\)/);
	const words = t => t.split(/\s+/).length;
	assert.ok(words(BOX_KERNEL_SPEC) - words(BOX_SCRIPT_SPEC) - words(MOVING_BOX_LINES) < 80, "a few sentences, no manual");
	assert.equal(BOX_KERNEL_SPEC.split("\n\n")[0], BOX_SCRIPT_SPEC.split("\n\n")[0], "what a box project is stays word for word");
	console.log("PASS the kernel spec differs from the base spec only in the sentences about over=, the notes, tx and render");
}

if (missing.length) {
	console.log(`SKIP 3 of 4 checks did not run (the tools on a kernel session, the headless turns, the Studio's box turn): ${missing.join("; ")}`);
	process.exit(process.env.COZYCLAY_KERNEL_TEST === "required" ? 1 : 0);
}

// --- the tools on a kernel session ---
{
	const kernel = startKernel();
	await kernel.call("new", "s", { form: "box" });
	const published = [], evals = [];
	const feed = deltaFeed({ kernel, session: "s", from: 1, send: (delta, revision) => published.push({ delta, revision }) });
	const [evalTool, inspectTool, txTool, renderTool] = createBoxKernelTools({ kernel, session: "s", changed: feed, onEval: e => evals.push(e) });
	const script = "table = box(1.2, 0.75, 0.8, at=(0, -1))\nbench = box(1.4, 0.45, 0.4, at=(0, 0.6))\nana = person(stand, at=(2, 2)) | pin(40, (0.3, 0.6)) | pin(60, bench, sit, face=180)\ns1 = shot(0, 96, subjects=[ana], size=medium)";
	const first = await evalTool.execute("c1", { code: script, look: "sheet" });
	const obs = (await kernel.call("measure", "s", {}));
	const text = textOf(first);
	assert.match(text, /^ok: \+table \+bench \+ana \+s1 \| 2 things \(2 boxes\), 1 person, 1 shot/);
	assert.ok(imageOf(first)?.data.length > 1000, `look=sheet adds a picture: ${text}`);
	assert.match(text, /contact sheet frames 0, 19, 38, 57, 76, 95$/m, "six frames spread over the shot");
	// every fact line the model read is a fact the kernel measures on the document now
	const lines = text.split("\n").slice(1).filter(l => !/^contact sheet/.test(l));
	for (const line of lines) assert.ok(obs.facts.some(f => line.endsWith(f.text)), `the line "${line}" is a measured fact`);
	assert.deepEqual(evals.map(e => [e.ok, e.revision]), [[true, 2]]);
	assert.equal(published.at(-1).revision, 2);
	assert.deepEqual(published.at(-1).delta.from, 1);

	const bad = textOf(await evalTool.execute("c2", { code: "x = box(1, 1, 1)\ny = foo(" }));
	assert.match(bad, /^error line 2: .+\. Nothing ran\.$/);
	assert.equal((await kernel.call("revision", "s", {})).revision, 2, "a failed eval leaves the revision");
	const over = textOf(await evalTool.execute("c3", { code: "s2 = shot(100, 140, size=wide, over=shot)" }));
	assert.match(over, /^error line 1: s2: over=shot is not built for box people yet/);

	assert.equal(textOf(await txTool.execute("t1", { action: "checkpoint", name: "set" })), "checkpoint set set at revision 2 (branch main)");
	assert.match(textOf(await evalTool.execute("c4", { code: "del(table)" })), /^ok: -table \| 1 thing \(1 box\), 1 person, 1 shot/);
	assert.equal(textOf(await txTool.execute("t2", { action: "undo" })), "undone: eval | 2 things (2 boxes), 1 person, 1 shot");
	assert.equal(textOf(await txTool.execute("t3", { action: "redo" })), "redone: eval | 1 thing (1 box), 1 person, 1 shot");
	assert.equal(textOf(await txTool.execute("t4", { action: "rollback", name: "set" })), "back at checkpoint set | 2 things (2 boxes), 1 person, 1 shot");
	assert.equal(textOf(await txTool.execute("t5", { action: "rollback", name: "nope" })), "rollback: no checkpoint nope");
	assert.match(textOf(await txTool.execute("t6", { action: "branch", name: "alt" })), /^on the new branch alt \| 2 things/);
	assert.match(textOf(await txTool.execute("t7", { action: "list" })), /^branch alt \(branches: main, alt\)\ncheckpoints: set \(revision 2, main\)\nundo \d+, redo 0$/);
	assert.match(textOf(await txTool.execute("t8", { action: "switch" })), /^switch: /, "switch without a name is refused in words");
	const revs = published.map(p => p.revision);
	assert.deepEqual(revs, [...revs].sort((a, b) => a - b), "deltas are published in revision order");
	// each delta starts at the revision the one before ended at: a follower gets every revision once
	assert.deepEqual(published.map(p => p.delta.from), [1, ...revs.slice(0, -1)]);
	assert.deepEqual(published.map(p => p.delta.to), revs);
	assert.equal(revs.at(-1), (await kernel.call("revision", "s", {})).revision, "the last delta ends at the kernel's revision");

	const scene = textOf(await inspectTool.execute("i1", {}));
	assert.match(scene, /^table = box\(1\.2, 0\.75, 0\.8, at=\(0, -1\)\) {2}# sculpt-k1$/m);
	const one = textOf(await inspectTool.execute("i2", { name: "table" }));
	assert.match(one, /^table: x -0\.6\.\.0\.6, y 0\.\.0\.75, z -1\.4\.\.-0\.6, 1 boxes$/m);
	assert.equal(textOf(await inspectTool.execute("i3", { name: "nope" })), "nope: not in the scene");
	const person = textOf(await inspectTool.execute("i4", { name: "ana" })).split("\n");
	const facts = (await kernel.call("inspect", "s", { name: "ana" })).facts;
	assert.ok(facts.length > 0);
	assert.equal(person.length, 1 + facts.length, "ana: her source line and one line per fact the kernel measures for her");
	for (const [i, f] of facts.entries()) assert.ok(person[1 + i].startsWith("ana f") && person[1 + i].endsWith(f.text), `the line "${person[1 + i]}" is the fact "${f.text}"`);
	// a person nothing was found about reads the kernel's own sentence for it, as facts(name) in a script does
	await evalTool.execute("c5", { code: "bo = person(stand, at=(-3, 3))" });
	assert.equal(textOf(await inspectTool.execute("i5", { name: "bo" })), "bo = person(stand, at=(-3, 3))  # character-k2\nbo f0-359 on the floor, and no object overlaps the box");
	assert.match(textOf(await evalTool.execute("c6", { code: "facts(bo)" })), /^bo f0-359 on the floor, and no object overlaps the box$/m);

	const plan = await renderTool.execute("r1", { view: "plan" });
	assert.equal(textOf(plan), "plan (top view)");
	assert.equal(Buffer.from(imageOf(plan).data, "base64").subarray(1, 4).toString(), "PNG");
	assert.equal(textOf(await renderTool.execute("r2", { view: "shot", shot: "s1", frame: 30 })), "shot s1 at frame 30");
	assert.equal(textOf(await renderTool.execute("r3", { view: "shot", shot: "zz" })), "render: zz is no shot");
	assert.equal(textOf(await renderTool.execute("r4", { view: "sheet", frames: [200] })), "render: NOT_FOUND: no shot owns frame 200");
	// the answer names the shot a frame was drawn through, says when the frame is not one of that shot's, and draws no frame the clip does not have
	assert.equal(textOf(await renderTool.execute("r5", { view: "shot", frame: 30 })), "shot s1 at frame 30");
	assert.equal(textOf(await renderTool.execute("r6", { view: "shot" })), "shot s1 at frame 0");
	const past = await renderTool.execute("r7", { view: "shot", shot: "s1", frame: 200 });
	assert.equal(textOf(past), "shot s1 at frame 200 (s1 spans frames 0-95)");
	assert.ok(imageOf(past));
	assert.equal(textOf(await renderTool.execute("r8", { view: "sheet", shot: "s1", frames: [0, 300] })), "contact sheet of s1 frames 0, 300 (s1 spans frames 0-95)");
	assert.equal(textOf(await renderTool.execute("r9", { view: "shot", frame: 200 })), "render: no shot owns frame 200");
	for (const args of [{ view: "plan", frame: 360 }, { view: "shot", shot: "s1", frame: -1 }, { view: "sheet", frames: [0, 9999] }]) {
		const r = await renderTool.execute("r10", args);
		assert.match(textOf(r), /^render: frame (360|-1|9999) is outside the clip \(frames 0-359\)$/);
		assert.equal(imageOf(r), undefined);
	}
	const ctx = await boxKernelContext(kernel, "s");
	assert.match(ctx, /^<studio-context>\n\{"form":"box","frames":360,"fps":24,"aspect":"16:9","scene":"table = box/);
	await kernel.close();
	assert.deepEqual(spreadFrames(0, 3), [0, 1, 2, 3]);
	assert.deepEqual(spreadFrames(10, 100), [10, 28, 46, 64, 82, 100]);
	console.log("PASS eval, inspect, tx and render answer from the kernel session; every fact line the model reads is measured on the document; deltas follow every change");
}

// --- a headless turn: a scripted model, no browser ---
{
	const { createFakeModel } = await import("../fixtures/fake-model.mjs");
	const { runHeadless } = await import("../../bin/agent/box-headless.mjs");
	const dir = mkdtempSync(join(tmpdir(), "box-headless-"));
	process.env.COZYCLAY_CONFIG_DIR = join(dir, "config");
	process.env.COZYCLAY_AGENT_SESSIONS_DIR = join(dir, "config", "agent-sessions");
	const fake = createFakeModel();
	// two turns of one conversation; the agent declares no shot in either
	fake.script([
		{ type: "toolCall", name: "eval", arguments: { code: "wall = box(4, 2.4, 0.2, at=(0, -2))\nbo = person(stand, at=(-1.5, 1)) | pin(48, (1.5, 1))" }, id: "e1" },
		{ type: "toolCall", name: "render", arguments: { view: "plan" }, id: "r1" },
		["Made a wall and a walk."],
		{ type: "toolCall", name: "eval", arguments: { code: "crate = box(0.5, 0.5, 0.5, at=(3, 3))" }, id: "e2" },
		["Added a crate."],
	]);
	const probe = file => spawnSync("ffprobe", ["-v", "error", "-count_frames", "-select_streams", "v:0", "-show_entries", "stream=nb_read_frames,width,height", "-of", "csv=p=0", file], { encoding: "utf8" }).stdout.trim();
	const { code, result } = await runHeadless({ text: "a person walks past a wall", then: ["add a crate"], model: "faux/scripted", out: join(dir, "out"), size: "320x180", runner: { models: fake.models, fauxProvider: fake } });
	assert.equal(code, 0, result.error ?? "");
	assert.equal(result.renderer, "kernel");
	assert.equal(result.evals, 2);
	assert.deepEqual(result.turns.map(t => [t.camera.by, t.video.frames]), [["harness", 360], ["harness", 360]], "no shot after either turn: the harness framed the people for each video");
	assert.equal(result.camera.by, "harness");
	assert.equal(result.frames, 360, "the harness's shot spans the timeline");
	assert.equal(probe(result.video), "320,180,360");
	assert.equal(probe(join(dir, "out", "video-t1.mp4")), "320,180,360");
	// the agent's document and session never held the harness's shot: it was made in a copy, which the video shows
	const doc = JSON.parse(readFileSync(result.project, "utf8"));
	assert.equal(doc.form, "box");
	const scene = doc.scenes.scenes[0];
	assert.equal(scene.objects.length, 2);
	assert.equal(scene.stage.characters.length, 1);
	assert.equal((scene.shotDocument?.shots ?? []).length, 0);
	assert.deepEqual(scene.stage.kernel.names.map(n => n.name), ["wall", "bo", "crate"]);
	const filmed = JSON.parse(readFileSync(result.project_video, "utf8")).scenes.scenes[0];
	assert.deepEqual(filmed.shotDocument.shots.map(s => [s.name, s.startFrame, s.endFrame]), [["harness_wide", 0, 359]]);
	assert.deepEqual(filmed.objects, scene.objects);
	const files = readdirSync(join(dir, "config", "agent-sessions")).filter(f => f.endsWith(".jsonl"));
	assert.equal(files.length, 1);
	const rows = readFileSync(join(dir, "config", "agent-sessions", files[0]), "utf8").split("\n").filter(Boolean).map(l => JSON.parse(l));
	const answers = rows.filter(r => r.message?.role === "toolResult");
	assert.deepEqual(answers.map(r => r.message.toolName), ["eval", "render", "eval"]);
	// what the second turn read: its context and its eval's answer know nothing of the harness's shot or of notes told to the harness
	const typed = rows.filter(r => r.message?.role === "user").map(r => JSON.stringify(r.message.content));
	assert.equal(typed.length, 2);
	assert.ok(typed.every(t => t.includes("</studio-context>")), "each typed message carries the box context, as analyze.mjs reads it");
	assert.ok(typed[1].includes("bo = person(stand") && !typed[1].includes("harness_wide"));
	assert.equal(answers[2].message.content.find(c => c.type === "text").text, "ok: +crate | 2 things (2 boxes), 1 person, 0 shots");
	const evalLines = readFileSync(join(dir, "out", "kernel-evals.jsonl"), "utf8").trim().split("\n").map(l => JSON.parse(l));
	assert.deepEqual(evalLines.map(e => [e.ok, e.revision]), [[true, 2], [true, 3]]);
	assert.match(readFileSync(join(dir, "out", "headless.log"), "utf8"), /cozykernel eval revision 2/);
	// a folder that holds an earlier run's journal is refused: the kernel would continue that project
	const again = await runHeadless({ text: "again", model: "faux/scripted", out: join(dir, "out"), size: "320x180", runner: { models: fake.models, fauxProvider: fake } });
	assert.equal(again.code, 2);
	assert.match(again.result.error, /holds the kernel journal of an earlier run/);

	// shots that cover part of the timeline: the video is those shots back to back, and the result counts the frames no shot owns
	fake.script([
		{ type: "toolCall", name: "eval", arguments: { code: "ana = person(stand, at=(0, 0)) | pin(100, (2, 0))\na = shot(0, 24, size=wide)\nb = shot(100, 130, subjects=[ana], eye=(4, 1.5, 4), look=(0, 1, 0), lens=35)" }, id: "e1" },
		["Two shots."],
	]);
	const part = await runHeadless({ text: "two short shots", model: "faux/scripted", out: join(dir, "part"), size: "320x180", runner: { models: fake.models, fauxProvider: fake } });
	assert.equal(part.code, 0, part.result.error ?? "");
	assert.deepEqual([part.result.camera.by, part.result.camera.frames_in_shots, part.result.camera.frames_outside_shots, part.result.frames], ["agent", 54, 306, 54]);
	assert.equal(probe(part.result.video), "320,180,54");
	assert.equal(part.result.project_video, undefined);
	rmSync(dir, { recursive: true, force: true });
	console.log("PASS headless turns with a scripted model: no browser; the document, videos drawn by the kernel (the harness's shot only in a copy), the session log and one eval line per kernel eval");
}

// --- the Studio's box turn on the kernel (COZYCLAY_KERNEL=1): the page is told the document, then every change; the
// session's journal outlives the kernel process ---
{
	const { kernelBoxTurn, closeBoxKernel, kernelSessionName } = await import("../../bin/agent/box-kernel-session.mjs");
	const { createStudioEvents } = await import("../../bin/agent/studio-events.mjs");
	const dir = mkdtempSync(join(tmpdir(), "box-kernel-session-"));
	const env = { ...process.env, COZYCLAY_CONFIG_DIR: dir };
	const events = [];
	const hub = { sendEvent: (workspaceId, name, payload) => { events.push({ workspaceId, name, payload }); return 1; } };
	// the page's side of the channel: its event frames reach the sidecar as agent-routes.mjs publishes them
	const studio = createStudioEvents();
	const page = (name, payload, workspaceId = "w1") => studio.publish({ name, payload, workspaceId });
	const until = async (what, test) => { for (let i = 0; i < 400; i++) { if (test()) return; await new Promise(r => setTimeout(r, 10)); } assert.fail(`${what} did not arrive`); };
	const turn = await kernelBoxTurn({ sessionId: "conv/1", hub, workspaceId: "w1", events: studio, env });
	assert.equal(kernelSessionName("conv/1"), "box-conv_1");
	assert.deepEqual(events.map(e => [e.workspaceId, e.name, e.payload.session, e.payload.revision]), [["w1", "kernel.document", "box-conv_1", 1]]);
	assert.equal(events[0].payload.document.form, "box");
	assert.match(turn.context, /"scene":"\(empty\)"/);
	const [evalTool, , txTool] = turn.tools;
	await evalTool.execute("e1", { code: "crate = box(0.5, 0.5, 0.5)" });
	await txTool.execute("t1", { action: "checkpoint", name: "one" });
	await evalTool.execute("e2", { code: "crate = crate | move(1, 0)" });
	assert.deepEqual(events.slice(1).map(e => [e.name, e.payload.revision, e.payload.delta.from, e.payload.delta.to]), [["kernel.delta", 2, 1, 2], ["kernel.delta", 3, 2, 3]]);
	assert.ok(events[1].payload.delta.changes.some(c => c.in === "objects" && c.record?.name === "crate"), "the delta carries the new record");
	const again = await kernelBoxTurn({ sessionId: "conv/1", hub, workspaceId: "w1", events: studio, env });
	assert.equal(events.length, 3, "a second turn of the same conversation on the same kernel sends no document again");

	// the page edits: its patch lands in the kernel's document, comes back as the next delta, then is acknowledged
	const crateId = events[1].payload.delta.changes.find(c => c.in === "objects").id;
	assert.equal(page("kernel.patch", { session: "box-conv_1", id: "p1", base: 3, ops: [{ op: "set", in: "objects", id: crateId, fields: { x: 2.5 } }] }), 1, "one receiver heard the patch");
	await until("the answer to patch p1", () => events.some(e => e.name === "kernel.patched"));
	assert.deepEqual(events.slice(3).map(e => [e.name, e.payload.revision, e.payload.delta?.from ?? null, e.payload.id ?? null]), [["kernel.delta", 4, 3, null], ["kernel.patched", 4, null, "p1"]]);
	assert.equal(events[3].payload.delta.changes.find(c => c.in === "objects" && c.id === crateId).record.x, 2.5);
	// a patch made on a revision that is no longer current, and one the kernel cannot read: refused in the kernel's words,
	// and the page is sent the whole document to put its copy back
	page("kernel.patch", { session: "box-conv_1", id: "p2", base: 3, ops: [{ op: "set", in: "objects", id: crateId, fields: { x: 9 } }] });
	await until("the document after the refused p2", () => events.length >= 7);
	assert.deepEqual(events.slice(5, 7).map(e => [e.name, e.payload.id ?? null, e.payload.error?.code ?? null, e.payload.revision ?? null]), [["kernel.refused", "p2", "CONFLICT", null], ["kernel.document", null, null, 4]]);
	page("kernel.patch", { session: "box-conv_1", id: "p3", ops: [{ op: "no-such-op" }] });
	await until("the document after the refused p3", () => events.length >= 9);
	assert.deepEqual(events.slice(7, 9).map(e => [e.name, e.payload.id ?? null, e.payload.error?.code ?? null]), [["kernel.refused", "p3", "INVALID_ARGUMENT"], ["kernel.document", null, null]]);
	assert.equal(typeof events[7].payload.error.message, "string");
	const held = events[8].payload.document.scenes.scenes[0];
	assert.equal(held.objects.find(o => o.id === crateId).x, 2.5, "refused patches changed nothing");
	// a page that connected again asks for the document; a patch or hello for another session, or from another workspace, reaches nobody
	page("kernel.hello", {});
	await until("the document after hello", () => events.length >= 10);
	assert.deepEqual([events[9].name, events[9].payload.session, events[9].payload.revision], ["kernel.document", "box-conv_1", 4]);
	assert.equal(page("kernel.patch", { session: "box-other", ops: [] }), 0);
	assert.equal(page("kernel.hello", { session: "box-conv_1" }, "w2"), 0);
	// an agent change and a page patch at the same moment: every revision is sent once, each delta starting where the one before ended
	const both = [evalTool.execute("e3", { code: "lamp = box(0.2, 1.5, 0.2, at=(-1, 1))" }), page("kernel.patch", { session: "box-conv_1", id: "p4", ops: [{ op: "set", in: "objects", id: crateId, fields: { z: 1 } }] })];
	await both[0];
	await until("the answer to patch p4", () => events.some(e => e.name === "kernel.patched" && e.payload.id === "p4"));
	const sent = events.slice(10).filter(e => e.name === "kernel.delta").map(e => [e.payload.delta.from, e.payload.delta.to]);
	assert.equal(sent[0][0], 4);
	assert.equal(sent.at(-1)[1], 6);
	for (let i = 1; i < sent.length; i++) assert.equal(sent[i][0], sent[i - 1][1], "deltas join end to start");
	// the next turn's context tells the model that the page changed a thing its script declared
	const after = await kernelBoxTurn({ sessionId: "conv/1", hub, workspaceId: "w1", events: studio, env });
	assert.match(after.context, /crate = crate \| move\(1, 0\) {2}# sculpt-k1 # edited outside the script/);
	const count = events.length;
	await closeBoxKernel();
	assert.equal(page("kernel.hello", {}), 0, "a closed kernel hears no page");
	// a new kernel process continues the session from its journal: the checkpoint and the undo history are still there
	const restarted = await kernelBoxTurn({ sessionId: "conv/1", hub, workspaceId: "w1", events: studio, env });
	assert.equal(events.length, count + 1);
	assert.equal(events.at(-1).name, "kernel.document");
	assert.equal(events.at(-1).payload.revision, 6);
	assert.match(restarted.context, /crate = crate \| move\(1, 0\)/);
	const back = textOf(await restarted.tools[2].execute("t2", { action: "rollback", name: "one" }));
	assert.equal(back, "back at checkpoint one | 1 thing (1 box), 0 people, 0 shots");
	assert.ok(again.tools.length === 4);
	// the same conversation in another workspace: that page is sent the whole document
	await kernelBoxTurn({ sessionId: "conv/1", hub, workspaceId: "w2", events: studio, env });
	assert.deepEqual([events.at(-1).workspaceId, events.at(-1).name], ["w2", "kernel.document"]);
	await closeBoxKernel();
	rmSync(dir, { recursive: true, force: true });
	console.log("PASS the Studio's box turn on the kernel: the page is sent the document, then every revision once as a delta; its own patches land or are refused with the document sent again; checkpoints outlive the kernel process");
}
