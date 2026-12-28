// node tools/run-qa.mjs --scene scene/qa-keep-work.mjs
// A person's edits and an agent's code on one scene: neither is lost without a word, also when a host shows another scene.
import assert from "node:assert/strict";
import { mkdirSync, mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { openSceneHost } from "../bin/scene/host.mjs";
import { serveScene } from "../bin/scene/serve.mjs";
import { cameraBrowser } from "../test/camera-browser-harness.mjs";

const folder = mkdtempSync(join(tmpdir(), "qa-keep-")), host = openSceneHost(), b = await cameraBrowser();
const sceneIn = name => { mkdirSync(join(folder, name)); const file = join(folder, name, "content.js"); host.ensureScene(file); return file; };
const first = sceneIn("first"), second = sceneIn("second");
let server;
try {
	server = await serveScene({ port: 0, file: first });
	const { port } = server.address(), run = host.openTools(), tool = (name, args = {}, file = first) => run({ file, port }, "scene_" + name, args);
	const control = (...steps) => tool("control", { steps: steps.map(([action, args = {}]) => ({ action, args })) });
	const edit = async (...edits) => tool("edit", { revision: (await tool("read")).revision, edits });
	const saved = () => { try { return JSON.parse(readFileSync(join(folder, "first/edits.json"), "utf8")).entries["cozyclay.scenes.v5"] ?? ""; } catch { return ""; } };
	const open = async () => { await b.navigate(`http://127.0.0.1:${port}/scene/`); await b.waitFor("window.__cozyclay?.shotCam && document.querySelector('.hierarchy-row')"); };
	await open();

	// An object the user moved keeps its place, and the agent reads which fields that is.
	const [cube] = (await control(["object.update", { id: "three-id:cube", patch: { x: 2 } }])).objects;
	assert.deepEqual([cube.position[0], cube.byHand], [2, ["x"]]);
	const moved = await edit(["scene.add(shape", "shape.position.set(5, 1, 0); scene.add(shape"]);
	assert.deepEqual(moved.preview.objects[0].position, [2, 1, 0]);
	assert.match(moved.preview.note, /byHand.*object\.reset/);
	assert.equal((await control(["object.reset", { id: "three-id:cube" }])).objects[0].position[0], 5, "given back to the module");

	// An object the user removed is named, not just missing.
	const without = await control(["object.remove", { objectId: "three-id:cube" }]);
	assert.deepEqual([without.removedObjects, without.removedByHand.map(row => row.id)], [["three-id:cube"], ["three-id:cube"]]);
	assert.match(without.note, /removedByHand.*object\.reset/);
	assert.equal((await control(["object.reset", { id: "three-id:cube" }])).removedByHand, undefined);

	// A lens is not the camera's way: the module moves the camera on under the lens the user chose.
	await edit(["cuts: [],", 'cuts: [{ name: "One", start: 0 }],\n\t\tcameraFrame() { camera.position.set(0, 1, 9); camera.lookAt(0, 0, 0); },']);
	const [one] = (await tool("status")).cuts;
	await control(["shot.setLens", { fovDeg: 20 }]);
	await edit(["camera.position.set(0, 1, 9)", "camera.position.set(6, 1, 6)"]);
	const camera = () => b.evaluate("new Promise(done => requestAnimationFrame(() => requestAnimationFrame(() => { const c = window.__cozyclay.shotCam; done([Math.round(c.position.x), Math.round(c.fov)]); })))");
	assert.deepEqual([await camera(), (await tool("status")).cuts[0].id], [[6, 20], one.id]);
	await control(["shot.reset"]);

	// Undo after the module took an object away goes to the step before it, not through steps that change nothing.
	await control(["pencil.add", { points: [[0, 0, 0], [1, 0, 0]] }], ["object.update", { id: "three-id:cube", patch: { x: 1 } }], ["object.update", { id: "three-id:cube", patch: { x: 3 } }]);
	await edit(["scene.add(shape, ", "scene.add("]);
	assert.equal((await control(["undo"])).pencil, undefined, "the pencil stroke is what is left to undo");

	// The picture format the module's camera asks for.
	const tall = await edit(["PerspectiveCamera(38, 16 / 9,", "PerspectiveCamera(38, 9 / 16,"]);
	assert.equal(tall.preview.error, undefined);
	const { width, height } = await tool("capture");
	assert.ok(height > width, "a tall picture: " + width + " x " + height);

	// The host shows the second scene while the first one's page is still open. That page asks for its channel again and
	// is sent away: it does not take the second scene for its own.
	await b.evaluate("window.dispatchEvent(new Event('cozyclay:save-edits')), true");
	const mine = JSON.parse(saved()).activeSceneId, kept = saved();
	const asked = new Promise(resolve => server.on("request", (req, res) => { if (req.url.startsWith("/scene/events")) res.once("close", () => resolve(res.statusCode)); }));
	const other = await tool("edit", { revision: (await tool("read", {}, second)).revision, edits: [['id: "main"', 'id: "other"']] }, second).catch(error => error);
	assert.ok(!(other instanceof Error) || /different file/.test(other.message), String(other));
	assert.equal((await fetch(`http://127.0.0.1:${port}/__cozyclay/scene`, { method: "POST", body: JSON.stringify({ file: second }) })).status, 200);
	assert.equal(await asked, 204);
	await b.afterPaint();
	assert.deepEqual([JSON.parse(saved()).activeSceneId, saved()], [mine, kept], "the first scene's edits are as they were");
	await open();
	assert.equal((await tool("status", {}, second)).sceneId, "source-other");
	console.log("PASS edits by hand and by an agent live together, and each scene keeps its own");
} finally {
	b.close();
	server?.close();
	server?.closeAllConnections();
	host.dispose();
	rmSync(folder, { recursive: true, force: true });
}
