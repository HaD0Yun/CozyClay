// Hand edits of a scene a host named by id, against the real server: they live in the scene's folder and follow it.
import assert from "node:assert/strict";
import { existsSync, mkdtempSync, readFileSync, readdirSync, renameSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { initScene } from "../bin/scene/file.mjs";
import { openSceneHost } from "../bin/scene/host.mjs";
import { serveScene } from "../bin/scene/serve.mjs";
import { openSceneEdits } from "../src/scene-node/scene-edits.js";
import { addPencilStroke, bindPencilStrokes, clearPencilStrokes, pencilState, undoPencilStroke } from "../src/scene-node/pencil-store.js";

const root = mkdtempSync(join(tmpdir(), "cozyclay-edits-"));
const folder = name => join(root, name);
const moduleIn = name => join(folder(name), "content.js");
const editsIn = name => join(folder(name), "edits.json");
const saved = name => JSON.parse(readFileSync(editsIn(name), "utf8")).entries;

const originalFetch = globalThis.fetch;
const originalStorage = Object.getOwnPropertyDescriptor(globalThis, "localStorage");
const browser = new Map();
Object.defineProperty(globalThis, "localStorage", { configurable: true, value: {
	get length() { return browser.size; }, key: i => [...browser.keys()][i], getItem: name => browser.get(name) ?? null,
} });
initScene(moduleIn("first"));
initScene(moduleIn("second"));
const server = await serveScene({ port: 0, file: moduleIn("first"), sceneId: "a", hostSecret: null });
const base = "http://127.0.0.1:" + server.address().port;
globalThis.fetch = (url, options) => originalFetch(new URL(url, base), options);
const reported = [];
const fail = error => { reported.push(error.message); };
const show = (id, name, fresh) => fetch("/__cozyclay/scene", { method: "POST", body: JSON.stringify({ id, file: moduleIn(name), fresh }) });
const open = async oldScope => {
	const page = await (await fetch("/scene/")).text();
	return openSceneEdits(/data-scene="([^"]+)"/.exec(page)[1], oldScope, fail);
};

try {
	browser.set("cozyclay.oldhash.scenes", "moved cube");
	browser.set("cozyclay.other.scenes", "another file");
	const first = await open("oldhash");
	await first.flush();
	assert.deepEqual(saved("first"), { scenes: "moved cube" });
	assert.equal(browser.get("cozyclay.oldhash.scenes"), "moved cube");
	first.setItem("scenes", "moved again");
	await first.flush();
	assert.equal((await open("oldhash")).getItem("scenes"), "moved again");
	console.log("PASS browser edits are brought over once and later edits win");

	renameSync(folder("first"), folder("renamed"));
	assert.equal((await show("a", "renamed")).status, 200);
	first.setItem("scenes", "after rename");
	await first.flush();
	assert.equal(saved("renamed").scenes, "after rename");
	assert.equal(existsSync(folder("first")), false);
	console.log("PASS an open page keeps saving to its scene after the folder is renamed");

	assert.equal((await show("b", "second")).status, 200);
	first.setItem("scenes", "late save");
	await first.flush();
	assert.equal(saved("renamed").scenes, "late save");
	assert.equal(existsSync(editsIn("second")), false);
	assert.equal((await open("none")).getItem("scenes"), null);
	console.log("PASS a late save goes to its own scene, not to the one now shown");

	const source = readFileSync(moduleIn("second"), "utf8");
	writeFileSync(editsIn("second"), "{ damaged");
	assert.equal((await open("none")).getItem("scenes"), null);
	const aside = readdirSync(folder("second")).find(name => name.startsWith("edits.json.damaged-"));
	assert.equal(readFileSync(join(folder("second"), aside), "utf8"), "{ damaged");
	const newer = JSON.stringify({ version: 99, entries: {} });
	writeFileSync(editsIn("second"), newer);
	const locked = await open("none");
	locked.setItem("scenes", "must not be written");
	await locked.flush();
	assert.equal(locked.readOnly, true);
	assert.equal(readFileSync(editsIn("second"), "utf8"), newer);
	assert.equal(readFileSync(moduleIn("second"), "utf8"), source);
	console.log("PASS damaged edits are set aside and newer ones are left alone");

	assert.deepEqual(reported, []);
	rmSync(folder("renamed"), { recursive: true });
	first.setItem("scenes", "scene deleted");
	await assert.rejects(first.flush(), /folder is gone/);
	assert.deepEqual(reported, ["The scene's folder is gone."]);
	assert.equal(existsSync(folder("renamed")), false);
	assert.equal((await fetch("/scene/edits?scene=unknown")).status, 404);
	assert.equal((await fetch("/scene/edits?scene=unknown", { headers: { Origin: "http://example.com" } })).status, 403);
	console.log("PASS a deleted scene is reported and never recreated by a save");

	rmSync(editsIn("second"));
	writeFileSync(moduleIn("second"), "// built earlier\n" + source);
	const before = await open("none");
	before.setItem("scenes", "old build");
	await before.flush();
	assert.equal((await show("b", "second", true)).status, 200);
	assert.equal(readFileSync(moduleIn("second"), "utf8"), source);
	before.setItem("scenes", "old page closing");
	await assert.rejects(before.flush(), /Unknown scene/);
	assert.equal(existsSync(editsIn("second")), false);
	console.log("PASS a scene that starts over does not get the old page's edits back");

	// A browser that has no keepalive budget left refuses the request at once; the edit is saved without it.
	assert.equal((await show("k1", "second")).status, 200);
	const direct = globalThis.fetch, tight = await open("none");
	globalThis.fetch = (url, options) => (options?.keepalive ? Promise.reject(new TypeError("Failed to fetch")) : direct(url, options));
	const told = reported.length;
	tight.setItem("cozyclay.tight", "kept");
	await tight.flush();
	globalThis.fetch = direct;
	assert.equal(saved("second")["cozyclay.tight"], "kept");
	assert.equal(reported.length, told, "and nobody is told of a failure");
	console.log("PASS a refused keepalive save goes again without keepalive");

	const host = openSceneHost(), at = { file: moduleIn("third"), port: 1 };
	try {
		assert.equal(host.ensureScene(at.file), true);
		assert.equal(host.ensureScene(at.file), false);
		const run = host.openTools();
		const { revision } = await run(at, "scene_read", {});
		await assert.rejects(run(at, "scene_write", { revision, source: "export default (" }), /SyntaxError/);
		assert.equal((await run(at, "scene_read", {})).revision, revision);
		assert.match(host.guide, /^# /);
	} finally { host.dispose(); }
	console.log("PASS a host makes, reads and edits a scene through the one host module");

	// pencil-notes-2: strokes persist per scene through edits.json, undo/clear persist, malformed data is ignored.
	assert.equal((await show("p1", "second")).status, 200);
	const p1 = await open("none");
	bindPencilStrokes(p1, "source-main");
	addPencilStroke({ id: "s1", color: "#ffbf47", points: [[0, 0, 0], [1, 0, 0]] });
	addPencilStroke({ id: "s2", color: "#38bdf8", points: [[0, 1, 0], [1, 1, 0]] });
	await p1.flush();
	// Another scene id in the same store must not inherit strokes.
	bindPencilStrokes(p1, "source-other");
	assert.deepEqual(pencilState().strokes, []);
	// Reopening the original scene restores both strokes from edits.json.
	const pUndo = await open("none");
	bindPencilStrokes(pUndo, "source-main");
	assert.deepEqual(pencilState().strokes.map(s => s.id), ["s1", "s2"]);
	// Undo and clear both persist across reload.
	undoPencilStroke();
	await pUndo.flush();
	const pClear = await open("none");
	bindPencilStrokes(pClear, "source-main");
	assert.deepEqual(pencilState().strokes.map(s => s.id), ["s1"]);
	clearPencilStrokes();
	await pClear.flush();
	const pReload = await open("none");
	bindPencilStrokes(pReload, "source-main");
	assert.deepEqual(pencilState().strokes, []);
	// Malformed stored strokes are treated as none without throwing or losing other edits.
	pReload.setItem("cozyclay.scene-pencil.v1", "{bad");
	await pReload.flush();
	bindPencilStrokes(await open("none"), "source-main");
	assert.deepEqual(pencilState().strokes, []);
	pReload.setItem("cozyclay.scene-pencil.v1", JSON.stringify({ version: 1, scenes: { "source-main": [{ id: "bad", color: "#fff", points: [[0, null, 0], [1, 1, 1]] }] } }));
	await pReload.flush();
	bindPencilStrokes(await open("none"), "source-main");
	assert.deepEqual(pencilState().strokes, []);
	bindPencilStrokes(null, null);
	console.log("PASS pencil strokes persist per scene through edits.json, store undo/clear, and ignore malformed data");
} finally {
	globalThis.fetch = originalFetch;
	if (originalStorage) Object.defineProperty(globalThis, "localStorage", originalStorage);
	else delete globalThis.localStorage;
	await new Promise(resolve => { server.close(resolve); server.closeAllConnections(); });
	rmSync(root, { recursive: true, force: true });
}
