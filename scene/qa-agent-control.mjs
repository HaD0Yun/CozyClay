// node tools/run-qa.mjs --scene scene/qa-agent-control.mjs
// What an agent does with the open editor through its tools: a shot the user made hides the module's cuts until the
// agent puts them back, objects move and come back, a rejected module is corrected in place, and a video comes out.
import assert from "node:assert/strict";
import { mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { openSceneHost } from "../bin/scene/host.mjs";
import { serveScene } from "../bin/scene/serve.mjs";
import { cameraBrowser } from "../test/camera-browser-harness.mjs";

const folder = mkdtempSync(join(tmpdir(), "qa-control-")), file = join(folder, "content.js"), host = openSceneHost();
const b = await cameraBrowser();
let server;
try {
	await b.send("Emulation.setDeviceMetricsOverride", { width: 1440, height: 900, deviceScaleFactor: 1, mobile: false });
	host.ensureScene(file);
	server = await serveScene({ port: 0, file });
	const { port } = server.address(), run = host.openTools(), tool = (name, args) => run({ file, port }, "scene_" + name, args);
	const picture = async args => (await tool("capture", args)).image;
	await b.navigate(`http://127.0.0.1:${port}/scene/`);
	await b.waitFor("window.__cozyclay?.shotCam && document.querySelector('.hierarchy-row')");

	// The user adds a shot by hand and has it fill the timeline; then the agent writes three cuts of its own.
	await b.click('[data-testid="cut-add"], .tl-track-add');
	await b.waitFor("document.querySelector('.dock-shot-look')");
	const [mine] = (await tool("status", {})).cuts;
	assert.equal(mine.byHand, true);
	await tool("control", { steps: [{ action: "shot.setRange", args: { shotId: mine.id, range: { startFrame: 0, endFrameExclusive: 240 } } }] });
	const { revision, source } = await tool("read", {});
	const cuts = source.replace("cuts: [],", 'cuts: [{ name: "Wide", start: 0 }, { name: "Side", start: 80 }, { name: "Top", start: 160 }],\n\t\tcameraFrame(f) { camera.position.set(...(f < 80 ? [0, 1, 9] : f < 160 ? [9, 1, 0] : [0, 9, 0.1])); camera.lookAt(0, 0.5, 0); },');
	const saved = await tool("write", { revision, source: cuts });
	assert.deepEqual(saved.preview.cuts.map(cut => cut.byHand), [true], "the user's shot stays, marked as made by hand");
	assert.match(saved.preview.note, /shot\.reset/, "and the agent is told how to get its own cuts");
	const hidden = await picture({ frame: 100 });

	const reset = await tool("control", { steps: [{ action: "shot.reset" }] });
	assert.deepEqual(reset.cuts.map(cut => [cut.name, cut.start, cut.byHand]), [["Wide", 0, undefined], ["Side", 80, undefined], ["Top", 160, undefined]], "the module's cuts are back");
	assert.equal(reset.note, undefined);
	assert.notEqual(await picture({ frame: 100 }), hidden, "and the picture is the module's camera");
	assert.deepEqual((await tool("control", { steps: [{ action: "undo" }] })).cuts.map(cut => cut.byHand), [true], "one undo brings the user's shot back");
	await tool("control", { steps: [{ action: "redo" }] });

	// Shots and objects by their IDs, several steps in one call; a wrong one says which and what there is.
	const status0 = await tool("status", {}), [wide, side] = status0.cuts, cube = status0.objects[0];
	const moved = await tool("control", { steps: [
		{ action: "shot.rename", args: { shotId: side.id, name: "Profile" } }, { action: "object.update", args: { id: cube.id, patch: { x: 2 } } },
		{ action: "playhead", args: { frame: 90 } }, { action: "shot.remove", args: { shotId: wide.id } } ] });
	assert.deepEqual([moved.cuts.map(cut => cut.name), moved.removedCuts, moved.objects[0].position[0], moved.frame], [["Profile"], [wide.id], 2, 90]);
	assert.deepEqual((await tool("status", {})).cuts.map(cut => cut.name), ["Profile", "Top"]);
	assert.ok(moved.done.every(step => step.changed !== false));
	const back = await tool("control", { steps: [{ action: "object.reset" }, { action: "shot.reset" }] });
	assert.deepEqual([back.objects[0].position[0], (await tool("status", {})).cuts.length], [0, 3]);
	await assert.rejects(tool("control", { steps: [{ action: "shot.remove", args: { shotId: "none" } }] }), /Step 1 \(shot\.remove\): .*none/);
	assert.equal((await tool("control", { steps: [{ action: "object.update", args: { id: cube.id, patch: { x: 0 } } }] })).done[0].changed, false, "a step that did nothing says so");
	await assert.rejects(tool("control", { steps: [{ action: "undo" }, { action: "shot.delete" }] }), /Step 2 \(shot\.delete\): no such action.*steps before it stand.*shot\.remove/s);
	await assert.rejects(tool("control", { steps: [{ action: "project.new" }] }), /no such action/, "the user's files are not the agent's");
	assert.ok("shot.setCameraRail" in (await tool("control", {})).actions);

	// A shot made where the module's camera moves keeps that move, for the agent and for the + of the timeline.
	const still2 = await tool("read", {});
	await tool("edit", { revision: still2.revision, edits: [["cameraFrame(f) {", "cameraFrame(f) { camera.position.set(f / 24, 2, 9); camera.lookAt(f / 24, 0, 0); return;"], ["cuts: [{ name: \"Wide\", start: 0 }, { name: \"Side\", start: 80 }, { name: \"Top\", start: 160 }],", "cuts: [],"]] });
	const free = await tool("control", { steps: [{ action: "shot.reset" }] });
	assert.equal(free.done[0].changed, false);
	assert.equal((await tool("status", {})).cuts.length, 0);
	const x = () => b.evaluate("new Promise(done => requestAnimationFrame(() => requestAnimationFrame(() => done(window.__cozyclay.shotCam.position.x))))"), at = async frame => { await tool("control", { steps: [{ action: "playhead", args: { frame } }] }); return x(); };
	const course = [await at(60), await at(150), await at(230)];
	assert.ok(Math.abs(course[2] - 230 / 24) < 0.01, "the module's camera moves: " + course);
	const made = await tool("control", { steps: [{ action: "shot.create", args: { range: { startFrame: 40, endFrameExclusive: 240 } } }] });
	assert.deepEqual(made.cuts.map(cut => [cut.start, cut.end]), [[40, 239]]);
	for (const [i, frame] of [60, 150, 230].entries()) assert.ok(Math.abs(await at(frame) - course[i]) < 0.05, "the shot keeps the move at " + frame);
	await assert.rejects(tool("control", { steps: [{ action: "shot.create", args: { range: { startFrame: 0, endFrameExclusive: 41 } } }] }), /Step 1 \(shot\.create\)/);
	await tool("control", { steps: [{ action: "shot.reset" }, { action: "playhead", args: { frame: 100 } }] });
	await b.click('[data-testid="cut-add"], .tl-track-add');
	await b.waitFor("document.querySelector('.dock-shot-look')");
	assert.ok(Math.abs(await at(130) - 130 / 24) < 0.05, "and so does a shot added by hand");
	await tool("write", { revision: (await tool("read", {})).revision, source: cuts });
	await tool("control", { steps: [{ action: "shot.reset" }] });

	// A module that does not load is corrected with the wrong part alone.
	const now = await tool("read", {});
	const wrong = { revision: now.revision, edits: [["scene.add(shape", "const twin = shape.clone(); twin.position.x = 3; scene.add(twin, shape"]] };
	const refused = await tool("edit", wrong).then(() => null, error => error.message);
	assert.match(refused, /Duplicate Three\.js root name|root name/);
	assert.equal((await tool("read", {})).revision, now.revision, "the file is as before");
	const retry = /retry:"([a-f0-9]{12})"/.exec(refused)[1];
	const fixed = await tool("edit", { revision: now.revision, retry, edits: [["twin.position.x = 3;", 'twin.position.x = 3; twin.name = "Twin"; twin.userData = { cozyId: "twin" };']] });
	assert.deepEqual(fixed.preview.objects.map(row => row.name).sort(), ["Cube", "Twin"]);
	const broken = await tool("edit", { revision: fixed.revision, edits: [["const sun", "const const sun"]] }).then(() => null, error => error.message);
	assert.match(broken, /retry:"/, "code that does not parse is kept as well");

	// The film as a file.
	const film = await tool("export", { height: 240 }), bytes = readFileSync(film.file);
	assert.deepEqual([film.frames, film.height, film.seconds, dirname(film.file)], [240, 240, 10, join(folder, "exports")]);
	assert.equal(bytes.toString("latin1", 4, 8), "ftyp", "an MP4");
	assert.ok(bytes.length > 5000);
	const top = (await tool("status", {})).cuts.at(-1);
	assert.equal((await tool("export", { height: 240, shotId: top.id })).frames, 80, "one shot alone");
	await assert.rejects(tool("export", { shotId: "none" }), /No such shot/);
	console.log("PASS an agent controls the open editor: shots, objects, corrections and the film");
} finally {
	b.close();
	server?.close();
	server?.closeAllConnections();
	host.dispose();
	rmSync(folder, { recursive: true, force: true });
}
