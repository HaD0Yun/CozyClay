#!/usr/bin/env node
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync } from "node:fs";
import { createServer } from "node:net";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { actionTable, validateAgentStep } from "../src/scene-node/agent-actions.js";
import { describe, describeDelta } from "../src/scene-node/describe-scene.js";
import { createSource } from "../src/scene-node/source.js";
import { openSceneHost } from "../bin/scene/host.mjs";

const root = fileURLToPath(new URL("..", import.meta.url));
const cli = join(root, "bin/scene/cli.mjs");

// 1. Action table and validator contract (ac-1, ac-5, PP-2, PP-3, PP-4).
const table = actionTable();
for (const forbidden of ["objects.replace", "cast.replace", "shot.set", "run.begin", "project.new", "asset.import", "export.shotVideo"]) {
	assert.equal(forbidden in table, false, `${forbidden} must not be offered to agents`);
}
for (const required of ["shot.reset", "object.update", "character.add", "character.addWaypoint", "view.setGridView", "pencil.add"]) {
	assert.equal(typeof table[required]?.args, "string");
	assert.equal(typeof table[required]?.summary, "string");
}
const ctx = {
	frames: 240,
	objects: [{ id: "three-id:cube", parent: null }, { id: "empty-1", parent: null }],
	characters: [{ id: "char-1" }],
	shots: [{ id: "shot-1", startFrame: 0, endFrame: 119, cameraKeys: [{ id: "key-1", frame: 0 }] }],
	moduleObjects: [{ id: "three-id:cube", name: "Cube" }],
};
assert.throws(() => validateAgentStep("objects.replace", { objects: [] }, ctx), /no such action/);
assert.throws(() => validateAgentStep("object.remove", { objectId: "missing" }, ctx), /Unknown objectId "missing".*three-id:cube, empty-1/);
assert.throws(() => validateAgentStep("character.update", { characterId: "nope", patch: { x: 1 } }, ctx), /Unknown characterId "nope".*char-1/);
assert.throws(() => validateAgentStep("shot.moveKey", { shotId: "shot-1", keyId: "bad", frame: 10 }, ctx), /Unknown keyId "bad".*key-1@f0/);
assert.throws(() => validateAgentStep("shot.setLens", { fovDeg: 0 }, ctx), /5\.\.120 deg/);
assert.throws(() => validateAgentStep("shot.setLens", { fovDeg: 999 }, ctx), /5\.\.120 deg/);
assert.throws(() => validateAgentStep("shot.setCameraRail", { shotId: "shot-1", points: [{ x: 0, z: 0 }] }, ctx), /at least 2/);
assert.throws(() => validateAgentStep("object.update", { id: "three-id:cube", patch: { color: "not-a-color" } }, ctx), /hex colour/);
assert.throws(() => validateAgentStep("object.group", { children: ["three-id:cube"], parent: "three-id:cube" }, ctx), /cycle/);
assert.throws(() => validateAgentStep("view.setGuideMode", { mode: "bogus" }, ctx), /Allowed: off, thirds, golden, center, safe/);
assert.throws(() => validateAgentStep("stage.setFilmback", { shotAspect: "99:1" }, ctx), /Allowed: 16:9/);
assert.throws(() => validateAgentStep("redo", { extra: 1 }, ctx), /takes no arguments/);
validateAgentStep("character.add", {}, ctx);
validateAgentStep("character.addWaypoint", { characterId: "char-1", frame: 48, x: 2, z: 1 }, ctx);
console.log("PASS agent action table validates arguments, lists known IDs, and excludes internal bulk writes");

// 2. Compact scene_status and control delta (ac-7, ac-16).
const makeView = (overrides = {}) => ({
	source: { template: { scenes: [{ objects: [], shotDocument: { shots: [] } }] }, instances: { bindingFor: row => row.id === "three-id:cube" } },
	projectName: "Demo", activeSceneId: "source-main", tlFrameCount: 240, tlFps: 24, selectedHierarchyId: "shot",
	shotAspectKey: "9:16", gridView: false, floor: true, pencil: [],
	environment: "rainy neon street", style: "noir film look", environmentImage: "data:image/png;base64,iVBORw0KGgo=",
	sceneObjects: [
		{ id: "three-id:cube", name: "Cube", renderer: "empty", x: 0, y: 0.5, z: 0, rotX: 0, rot: 0, rotZ: 0, scaleX: 1, scaleY: 1, scaleZ: 1, color: "#ffffff", parent: null, attach: null, hidden: false },
		{ id: "cube-2", name: "Red Box", renderer: "cube", x: 2, y: 0, z: 1, rotX: 0, rot: 45, rotZ: 0, scaleX: 1, scaleY: 1, scaleZ: 1, color: "#ff0000", parent: "three-id:cube", attach: null, hidden: true },
	],
	characters: [{ id: "char-1", subject: "", model: "x-bot-tpose", x: 1, y: 0, z: -1, rot: 0, scale: 1, posture: "stand", hidden: true, parent: null, tint: null, ikEdits: { keys: [{ frame: 0, tracks: {} }, { frame: 48, tracks: {} }] } }],
	shots: [{ id: "shot-1", name: "Wide", startFrame: 0, endFrame: 119, cameraKeys: [{ id: "key-1", frame: 0, framing: { fovDeg: 35 } }], camera: { mode: "rail", cameraRail: [{ x: -3, z: 5 }, { x: 3, z: 5 }] } }],
	...overrides,
});
const full = describe(makeView());
assert.equal(full.shotAspect, "9:16");
assert.equal(full.floor, true);
assert.equal(full.environment, "rainy neon street");
assert.equal(full.style, "noir film look");
assert.equal(full.environmentReference, true);
const plainStage = describe(makeView({ environment: "", style: "   ", environmentImage: null }));
assert.equal("environment" in plainStage, false);
assert.equal("style" in plainStage, false);
assert.equal("environmentReference" in plainStage, false);
assert.deepEqual(full.objects[0], { id: "three-id:cube", name: "Cube", position: [0, 0.5, 0] });
assert.equal(full.objects[1].kind, "cube");
assert.equal(full.objects[1].color, "#ff0000");
assert.equal(full.objects[1].parent, "three-id:cube");
assert.equal(full.objects[1].hidden, true);
assert.deepEqual(full.characters[0], { id: "char-1", name: "Figure 1", position: [1, 0, -1], poseKeys: 2, hidden: true, keyFrames: [0, 48] });
assert.deepEqual(full.cuts[0].keys, [{ id: "key-1", frame: 0 }]);
assert.equal(full.cuts[0].fovDeg, 35);
assert.equal(full.cuts[0].rail, true);
assert.deepEqual(full.cuts[0].railPoints, [[-3, 5], [3, 5]]);
const afterMove = describe(makeView({
	sceneObjects: [
		{ id: "three-id:cube", name: "Cube", renderer: "empty", x: 3, y: 0.5, z: 0, rotX: 0, rot: 0, rotZ: 0, scaleX: 1, scaleY: 1, scaleZ: 1, color: "#ffffff", parent: null, attach: null, hidden: false },
		{ id: "cube-2", name: "Red Box", renderer: "cube", x: 2, y: 0, z: 1, rotX: 0, rot: 45, rotZ: 0, scaleX: 1, scaleY: 1, scaleZ: 1, color: "#ff0000", parent: "three-id:cube", attach: null, hidden: true },
	],
}));
const delta = describeDelta(full, afterMove, [{ action: "object.update" }]);
assert.deepEqual(Object.keys(delta), ["objects"]);
assert.deepEqual(delta.objects, [{ id: "three-id:cube", name: "Cube", position: [3, 0.5, 0] }]);
console.log("PASS scene_status omits defaults while exposing needed fields, and control replies return deltas");

// 3. Static shot() collapses to 2 keys and 28800-frame limit is consistent (ac-11, ac-12).
const staticLong = createSource(({ THREE: T, group, mesh }) => {
	const g = group("Cube"); mesh(g, new T.BoxGeometry(), new T.MeshBasicMaterial());
	return { frames: 28800, cuts: [0], frame() {}, shot() { return [0, 1.5, 5, 0, 0.5, 0]; } };
});
const longDoc = staticLong.createDocument();
assert.equal(longDoc.scenes[0].shotDocument.shots[0].cameraKeys.length, 2, "static 28800-frame shot() stores 2 keys");
staticLong.dispose();
assert.throws(() => createSource(({ THREE: T }) => {
	const scene = new T.Scene(), camera = new T.PerspectiveCamera();
	return { scene, camera, frames: 50000, fps: 24, cuts: [{ name: "All", start: 0 }], cameraFrame() {} };
}), /28800/);
console.log("PASS static shot() collapses to two keys and cameraFrame() enforces the 28800-frame limit");

// 4. Server-down errors and CLI retry round-trip (ac-3, ac-14).
const temp = mkdtempSync(join(tmpdir(), "cozyclay-contract-"));
const file = join(temp, "content.js");
const host = openSceneHost();
try {
	host.ensureScene(file);
	const run = host.openTools();
	const closedPort = () => new Promise((resolve, reject) => {
	const srv = createServer();
	srv.once("error", reject);
	srv.listen(0, "127.0.0.1", () => { const { port } = srv.address(); srv.close(() => resolve(port)); });
});
const dead = { file, port: await closedPort() };
	await assert.rejects(run(dead, "scene_capture", { reference: "unknown" }), /Invalid argument: reference/);
	await assert.rejects(run(dead, "scene_capture", { reference: "environment", frame: 0 }), /Choose either reference/);
	await assert.rejects(run(dead, "scene_control", {}), /Scene editor unavailable/);
	await assert.rejects(run(dead, "scene_export", {}), /Scene editor unavailable/);
	const rd = await run(dead, "scene_read", {});
	const ed = await run(dead, "scene_edit", { revision: rd.revision, find: '"Cube"', replace: '"Box"', frames: [0] });
	assert.match(ed.preview.captureError, /Scene server is not running/);

	// CLI failed batch edit -> emits retry token -> second CLI invocation redeems it!
	const rev = JSON.parse(execFileSync(process.execPath, [cli, "read", "--file", file], { encoding: "utf8" })).revision;
	let retryErr = "";
	try {
		execFileSync(process.execPath, [cli, "edit", "--file", file, "--port", "1", "--revision", rev], {
			input: JSON.stringify({ edits: [['"Box"', '"Crate"'], ['"MISSING"', '"X"']] }),
			encoding: "utf8", stdio: "pipe",
		});
	} catch (error) { retryErr = error.stderr; }
	const token = /retry:"([a-f0-9]{12})"/.exec(retryErr)?.[1];
	assert.ok(token, "CLI emits a retry code on a failed batch edit: " + retryErr);
	const repaired = JSON.parse(execFileSync(process.execPath, [cli, "edit", "--file", file, "--port", "1", "--revision", rev], {
		input: JSON.stringify({ retry: token, edits: [["position.y = 0.5", "position.y = 1.5"]] }),
		encoding: "utf8", stdio: "pipe",
	}));
	assert.equal(repaired.changed, true);
	const updatedSource = readFileSync(file, "utf8");
	assert.ok(updatedSource.includes('"Crate"') && updatedSource.includes("position.y = 1.5"));
	console.log("PASS server-down control/export fail cleanly and CLI retry tokens work across invocations");
} finally {
	host.dispose();
	rmSync(temp, { recursive: true, force: true });
}
