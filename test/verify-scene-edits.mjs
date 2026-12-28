// Hand edits of a scene a host named by id, against the real server: they live in the scene's folder and follow it.
import assert from "node:assert/strict";
import { existsSync, mkdtempSync, readFileSync, readdirSync, renameSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { initScene } from "../bin/scene/file.mjs";
import { openSceneHost } from "../bin/scene/host.mjs";
import { serveScene } from "../bin/scene/serve.mjs";
import { openSceneEdits } from "../src/scene-node/scene-edits.js";
import { pencilActions, withOldStrokes } from "../src/scene-node/pencil-store.js";
import { createSession } from "../src/scene-node/session.js";
import { createSceneDocument, readSceneDocument, serializeSceneDocument } from "../src/scenes.js";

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

	// Two pages on one scene: the one that only looked around does not put the old scene back.
	assert.equal((await show("p1", "second")).status, 200);
	const worker = await open("none"), onlooker = await open("none");
	worker.setItem("scenes", "moved");
	await worker.flush();
	onlooker.setItem("view", "frame 12");
	await onlooker.flush();
	assert.deepEqual([saved("second").scenes, saved("second").view], ["moved", "frame 12"]);
	const { readEdits, writeEdits } = await import("../bin/scene/edits.mjs"), neighbour = join(folder("second"), "other.mjs");
	writeEdits(neighbour, JSON.stringify({ version: 1, entries: { scenes: "other" } }));
	assert.deepEqual([readEdits(neighbour).entries.scenes, readEdits(moduleIn("second")).entries.scenes], ["other", "moved"], "two scene files in one folder");
	console.log("PASS a page saves what it changed and nothing else, for its own scene file");

	// Pencil strokes are part of the scene: undone in turn with other edits, saved with it, another scene has its own.
	const editor = createSession(createSceneDocument()), main = editor.scene().id;
	editor.bind({ editorCamRef: {} }, { ...pencilActions(editor), rename: ({ name }) => editor.edit(scene => ({ ...scene, name })) });
	const drawn = () => (editor.scene().pencil ?? []).map(stroke => stroke.points[1][0]);
	const draw = x => assert.ok(editor.perform("pencil.add", { points: [[0, 0, 0], [x, 0, 0]] }).ok);
	draw(1);
	editor.perform("rename", { name: "Stage" });
	draw(2);
	editor.undoScene();
	assert.deepEqual(drawn(), [1]);
	assert.equal(editor.scene().name, "Stage", "the stroke is the last step, not the rename before it");
	editor.redoScene();
	editor.scenes.createSceneDocumentFromUi();
	assert.deepEqual(drawn(), []);
	editor.scenes.selectSceneDocument(main);
	assert.deepEqual(drawn(), [1, 2]);
	assert.equal(editor.perform("pencil.add", { points: [[0, 0, 0]] }).ok, false);
	const reopened = document => readSceneDocument(serializeSceneDocument(document)).document.scenes[0].pencil;
	assert.deepEqual(reopened(editor.read()).map(stroke => stroke.points[1][0]), [1, 2]);
	editor.perform("pencil.clear");
	const old = JSON.stringify({ version: 1, scenes: { [main]: [{ id: "s1", color: "#fff", points: [[0, 0, 0], [7, 0, 0]] }, { id: "bad", color: "#fff", points: [[0, null, 0], [1, 1, 1]] }] } });
	const storage = { getItem: () => old };
	assert.deepEqual(withOldStrokes(editor.read(), storage).scenes[0].pencil, [], "strokes that were cleared do not come back");
	const earlier = { ...createSceneDocument(), activeSceneId: main, scenes: [{ ...createSceneDocument().scenes[0], id: main }] };
	assert.deepEqual(withOldStrokes(earlier, storage).scenes[0].pencil.map(stroke => stroke.id), ["s1"], "strokes of an earlier version are brought over, without a broken one");
	assert.equal(withOldStrokes(earlier, { getItem: () => "{bad" }), earlier);
	console.log("PASS pencil strokes belong to their scene: undo in turn, save, clear, and the ones of earlier versions");
} finally {
	globalThis.fetch = originalFetch;
	if (originalStorage) Object.defineProperty(globalThis, "localStorage", originalStorage);
	else delete globalThis.localStorage;
	await new Promise(resolve => { server.close(resolve); server.closeAllConnections(); });
	rmSync(root, { recursive: true, force: true });
}
