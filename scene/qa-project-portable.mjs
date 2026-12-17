// Real headless browser, production scene server and FileSystemFileHandles.
// Only substitute the OS dialogs so the suite needs no focus or permissions.
import assert from "node:assert/strict";
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { serveScene } from "../bin/scene/serve.mjs";
import { cameraBrowser, savedScene } from "../test/camera-browser-harness.mjs";
import { original, renamed, unrelated, projectName } from "../test/fixtures/portable-source.mjs";

const dir = mkdtempSync(join(tmpdir(), "cc-portable-"));
const file = join(dir, "장면 01.mjs");
const b = await cameraBrowser();
const servers = [];
const label = '[data-node-id="object:three-ship"] .hierarchy-row';
const card = "[data-testid=start-open-project-card]";
const ship = "window.__portableShip";
const active = `${ship}?.parent?.parent && window.__cozyclay?.editorCam`;
const object = `${savedScene}?.objects.find(o => o.id === "three-ship")`;
const incoming = process.env.QA_PORTABLE_IN;
const output = process.env.QA_PORTABLE_OUT;
const browserFile = "browser.cclayproject";
const exists = selector => `!!document.querySelector('${selector}')`;

async function visit(path, code) {
	writeFileSync(path, code);
	const server = await serveScene({ port: 0, file: path });
	servers.push(server);
	await b.navigate("http://127.0.0.1:" + server.address().port + "/scene/");
	await b.sample(`Boolean(${active} && ${exists(label)})`, "value", 30000);
	await b.evaluate(`(async () => {
		const root = await navigator.storage.getDirectory();
		const handle = await root.getFileHandle(${JSON.stringify(projectName)}, { create: true });
		window.showSaveFilePicker = async () => handle;
		window.showOpenFilePicker = async () => [handle];
		window.readSaved = async () => (await handle.getFile()).text();
		window.writeSaved = async text => {
			const stream = await handle.createWritable();
			await stream.write(text);
			await stream.close();
		};
		window.questions = [];
		window.confirm = message => { window.questions.push(message); return !!window.consent; };
	})()`);
}
async function click(selector) {
	await b.waitFor(exists(selector));
	await b.click(selector);
}
async function save() {
	await click("[data-testid=menu-file]");
	await click("[data-testid=topbar-save]");
	await b.waitFor(exists("[data-testid=project-save-status].status-saved"));
	await b.afterPaint();
	return b.evaluate("window.readSaved()");
}
async function open() {
	if (!await b.evaluate(exists(card))) {
		await click(".project-menu-trigger");
		await click('.project-menu [role="menuitem"]:first-of-type');
	}
	await click(card);
}

try {
	await visit(file, original);
	await b.click(label);
	const xy = await b.sample("(window.__gizmoHandles?.() ?? []).find(h => h.axis === 'x' && window.__gizmoPick?.(h.x,h.y) === 'x')");
	await b.drag(xy, 96, 0);
	const moved = await b.sample(object, "value && Math.abs(value.x) > 0.01");
	writeFileSync(file, renamed);
	await b.sample(`Boolean(${active} && ${ship}.name === 'freighter')`);
	await b.afterPaint();
	assert.equal((await b.evaluate(object)).x, moved.x);
	const saved = await save();
	const local = JSON.parse(saved);
	assert.equal(local.resources.sceneSource.code, renamed);
	assert.equal(local.scenes.scenes[0].objects[0].x, moved.x);
	assert.deepEqual(local.resources.sceneSource.roots, [{ name: "freighter", id: "three-ship" }]);
	if (output) {
		mkdirSync(output, { recursive: true });
		writeFileSync(join(output, browserFile), saved);
	}
	console.log("PASS", process.platform, "browser drag, live rename and file save", moved.x);

	const text = incoming ? readFileSync(join(incoming, browserFile), "utf8") : saved;
	const before = JSON.parse(text);
	assert.equal(before.resources.sceneSource.code, renamed);
	const expected = before.scenes.scenes[0].objects[0].x;
	assert.ok(Math.abs(expected) > 0.01);

	// A fresh origin has no old tab storage and a source with colliding IDs.
	const other = join(dir, "other.mjs");
	await visit(other, unrelated);
	assert.equal(await b.evaluate(`${ship}.geometry.type`), "SphereGeometry");
	await b.evaluate(`window.writeSaved(${JSON.stringify(text)})`);
	await open();
	await b.sample("window.questions.length");
	assert.equal(await b.evaluate(`${ship}.geometry.type`), "SphereGeometry");
	assert.equal(await b.evaluate("window.readSaved()"), text);
	await b.evaluate("window.consent = true");
	await open();
	await b.sample(`Boolean(${active} && ${ship}.name === 'freighter' && !${exists(card)})`);
	await b.afterPaint();
	const mounted = await b.evaluate(`(() => {
		const mesh = ${ship};
		mesh.updateWorldMatrix(true, false);
		return [mesh.geometry.type, mesh.children[0].geometry.type, mesh.matrixWorld.elements[12], window.questions.length];
	})()`);
	assert.deepEqual(mounted, ["BoxGeometry", "BoxGeometry", expected, 2]);
	assert.equal((await b.evaluate(object)).x, 0, "the external project's local copy stays separate");
	const again = JSON.parse(await save());
	assert.deepEqual(again.resources.sceneSource, before.resources.sceneSource);
	assert.equal(again.scenes.scenes[0].objects[0].x, expected);
	assert.equal(again.scenes.scenes[0].shotDocument.shots.length, 3);
	assert.equal(readFileSync(other, "utf8"), unrelated);
	if (output) {
		const shot = await b.send("Page.captureScreenshot", { format: "png" });
		writeFileSync(join(output, "restored.png"), Buffer.from(shot.data, "base64"));
	}
	console.log("PASS", process.platform, incoming ? "cross-OS" : "local", "browser open, decline, accept, mounted mesh, world X, rail timeline, re-save and isolation");
} catch (error) {
	console.error(await b.evaluate(`({ summary: document.body.innerText.slice(0, 900), questions: window.questions, type: ${ship}?.geometry?.type })`).catch(() => ({})));
	throw error;
} finally {
	b.close();
	for (const server of servers) { server.close(); server.closeAllConnections(); }
	rmSync(dir, { recursive: true, force: true });
}
