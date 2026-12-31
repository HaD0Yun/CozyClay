// node tools/run-qa.mjs --scene scene/qa-legacy-project.mjs
// A .cclayproject from 3.x has no module. An agent continues it through its tools: sees every scene, moves between
// them, edits, looks, exports. What it did survives a save and a second opening. The file is the tutorial's cafe.
import assert from "node:assert/strict";
import { mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { openSceneHost } from "../bin/scene/host.mjs";
import { serveScene } from "../bin/scene/serve.mjs";
import { cameraBrowser } from "../test/camera-browser-harness.mjs";

const project = JSON.parse(readFileSync(new URL("../public/tutorial/cafe.cclayproject", import.meta.url), "utf8"));
assert.equal(project.version, 5);
assert.equal(project.resources?.sceneSource, undefined);
const [cafe] = project.scenes.scenes, SCULPT = "sculpt-3";
// A browser without a graphics card cannot draw the whole cafe in time: the ground, one of its sculpts and the figure stay.
cafe.objects = cafe.objects.filter(row => row.id === SCULPT || (row.renderer === "plane" && !row.parent));
for (let n = 2; n <= 8; n++) project.scenes.scenes.push({ ...structuredClone(cafe), id: "scene-" + n, name: "SCENE 0" + n, order: n - 1 });

const folder = mkdtempSync(join(tmpdir(), "qa-legacy-")), file = join(folder, "content.js"), host = openSceneHost();
const b = await cameraBrowser();
let server;
try {
	await b.send("Emulation.setDeviceMetricsOverride", { width: 1440, height: 900, deviceScaleFactor: 1, mobile: false });
	host.ensureScene(file);
	server = await serveScene({ port: 0, file });
	const { port } = server.address(), run = host.openTools(), tool = (name, args = {}) => run({ file, port }, "scene_" + name, args);
	const control = (...steps) => tool("control", { steps: steps.map(([action, args]) => ({ action, ...(args && { args }) })) });
	// A browser without a graphics card may still be drawing the scene when the first picture is asked for.
	const picture = async frame => {
		for (let left = 4; ; left--) {
			try { return (await tool("capture", { frame })).image; }
			catch (error) { if (!left || !/not ready|in time/.test(error.message)) throw error; }
		}
	};
	const item = async id => {
		await b.waitFor("document.querySelector('[data-testid=menu-main]')");
		await b.click("[data-testid=menu-main]");
		await b.waitFor(`document.querySelector('[data-menu=main] [data-testid=${id}]')`);
		await b.click(`[data-menu=main] [data-testid=${id}]`);
	};
	const open = async () => {
		await b.navigate(`http://127.0.0.1:${port}/scene/`);
		await b.waitFor("window.__cozyclay?.shotCam && document.querySelector('.hierarchy-row')");
		await b.evaluate(`(async () => {
			const handle = await (await navigator.storage.getDirectory()).getFileHandle("cafe.cclayproject", { create: true });
			window.put = async text => { const out = await handle.createWritable(); await out.write(text); await out.close(); };
			window.saved = async () => (await handle.getFile()).text();
			window.showOpenFilePicker = async () => [handle];
			window.confirm = () => true;
		})()`);
	};
	const shown = () => b.waitFor("document.querySelector('[data-node-id=\"object:" + SCULPT + "\"]')");

	await open();
	assert.equal((await tool("status")).scenes, undefined, "one scene needs no list");
	await b.evaluate(`window.put(${JSON.stringify(JSON.stringify(project))})`);
	await item("menubar-open");
	await shown();

	// Everything in the file is there for the agent, with the way to change it.
	const before = await tool("status");
	assert.equal(before.error, undefined);
	assert.deepEqual([before.connected, before.active, before.sceneId, before.scenes.length], [true, false, cafe.id, 8]);
	assert.deepEqual(before.objects.map(row => row.id), cafe.objects.map(row => row.id));
	assert.equal(before.characters.length, cafe.stage.characters.length);
	assert.match(before.note, /scene_control.*File > Save/s);

	// Another scene uses the same IDs. An edit there leaves the first alone.
	const second = await control(["scene.select", { sceneId: "scene-2" }]);
	assert.deepEqual([second.sceneId, second.objects.length], ["scene-2", cafe.objects.length], "the scene shown is told in full");
	const [person] = second.characters, still = await picture(0);
	const edited = await control(["object.update", { id: SCULPT, patch: { y: 1.5 } }], ["object.add", { kind: "cube" }],
		["character.addWaypoint", { characterId: person.id, frame: 0, x: -0.6, z: -1.5 }], ["character.addWaypoint", { characterId: person.id, frame: 23, x: 0.4, z: -1.5 }]);
	assert.ok(edited.done.every(step => step.changed), JSON.stringify(edited.done));
	assert.equal(edited.objects.find(row => row.id === SCULPT).position[1], 1.5);
	assert.notEqual(await picture(0), still, "the picture shows the edit");
	const [measured] = (await tool("status", { inspect: [SCULPT], frames: [0] })).measurements;
	assert.ok(measured.objects[0].size[1] > 0, "a sculpt from the file is measured");
	await assert.rejects(control(["object.reset"]), /no module to go back to/);
	await assert.rejects(control(["scene.select", { sceneId: "none" }]), /Unknown sceneId "none".*scene-8/);
	assert.equal((await control(["scene.select", { sceneId: "scene-2" }])).done[0].changed, false);

	// A change of the module does not reach the project, and the agent is told so.
	const { revision, source } = await tool("read");
	const wrote = await tool("write", { revision, source: source.replace('"Cube"', '"Box"') });
	assert.match(wrote.preview.note, /only reach the module/);
	assert.equal((await tool("status")).sceneId, "scene-2", "the project stays open");
	const [shot] = (await control(["shot.create", { range: { startFrame: 0, endFrameExclusive: 24 } }])).cuts;
	const frames = [await picture(0), await picture(23)];
	assert.ok(frames[0] !== frames[1], "the figure walks in front of the shot camera");
	const film = await tool("export", { height: 240, shotId: shot.id });
	assert.equal(film.frames, 24);

	// Save, a new page, and the same file again.
	await item("topbar-save");
	await b.waitFor("document.querySelector('[data-testid=project-save-status].status-saved')");
	const kept = JSON.parse(await b.evaluate("window.saved()")).scenes.scenes;
	assert.equal(kept.length, 8);
	assert.deepEqual([kept[0], kept[1]].map(row => row.objects.find(o => o.id === SCULPT).y), [cafe.objects.find(o => o.id === SCULPT).y, 1.5]);
	for (const [i, row] of kept.entries()) assert.deepEqual(row.objects.find(o => o.id === SCULPT).recipe, project.scenes.scenes[i].objects.find(o => o.id === SCULPT).recipe, "sculpt geometry is kept");
	await open();
	await item("menubar-open");
	await shown();
	const again = await tool("status");
	assert.deepEqual([again.sceneId, again.scenes.length, again.objects.length], ["scene-2", 8, cafe.objects.length + 1]);
	assert.deepEqual([await picture(0), await picture(23)], frames, "and the pictures are the same");
	console.log("PASS an agent continues a 3.x project: its scenes, edits, pictures, film, save and reopening");
} finally {
	b.close();
	server?.close();
	server?.closeAllConnections();
	host.dispose();
	rmSync(folder, { recursive: true, force: true });
}
