// Run under tools/qa-browser.mjs after npm run build:scene. The selected
// module is always a temporary fixture. Never edit the user's working file.
import assert from "node:assert/strict";
import { execFile } from "node:child_process";
import { promisify } from "node:util";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { resolve, join } from "node:path";
import { Client } from "@modelcontextprotocol/sdk/client/index.js";
import { StdioClientTransport } from "@modelcontextprotocol/sdk/client/stdio.js";
import { restoreCast, cameraBrowser } from "../test/camera-browser-harness.mjs";
import { serveScene } from "../bin/scene/serve.mjs";
import { initScene, readScene } from "../bin/scene/file.mjs";

const temp = mkdtempSync(join(tmpdir(), "scene bridge-"));
const file = join(temp, "content.js");
// The starter has no cuts. This suite needs a moving camera with a rail, so its module adds one.
writeFileSync(file, initScene(file).source.replace("cuts: [],", `cuts: [{ name: "Orbit", start: 0, keys: [0, 60, 120, 180, 239] }],
		cameraFrame(f) {
			const a = f / 239;
			camera.position.set(4 * Math.sin(a), 1.5, 4 * Math.cos(a));
			camera.lookAt(0, 0.5, 0);
		},`));
const initial = readScene(file);
const server = await serveScene({ port: 0, file });
const port = String(server.address().port);
const b = await cameraBrowser();
const url = "http://127.0.0.1:" + port + "/scene/";
const node = process.execPath, command = resolve("bin/cozyclay.mjs");
const options = ["--port", port, "--file", file];
const client = new Client({ name: "scene-browser-test", version: "1" });
async function cli(action, args = []) {
	const { stdout } = await promisify(execFile)(node, [command, "scene", action, ...options, ...args]);
	return JSON.parse(stdout);
}
async function call(name, args = {}) {
	const result = await client.callTool({ name: "scene_" + name, arguments: args });
	assert.ok(!result.isError, result.content[0].text);
	return { ...JSON.parse(result.content[0].text), jpeg: result.content[1]?.data };
}
const { waitFor } = b;
const ready = "window.__cozyclay?.editorCam && document.querySelector('.shot-filmstrip canvas[data-frame]')";
// A red marker sits above the horizon. Both transports read the same WebGL
// target, so comparing their bytes alone does not detect an inverted image.
async function upright(jpeg) {
	const marker = await b.evaluate(`(async () => {
		const img = new Image();
		img.src = "data:image/jpeg;base64,${jpeg}";
		await img.decode();
		const { width, height } = img;
		const ctx = Object.assign(document.createElement("canvas"), { width, height }).getContext("2d");
		ctx.drawImage(img, 0, 0);
		const { data } = ctx.getImageData(0, 0, width, height);
		let top = 0, bottom = 0;
		for (let i = 0; i < data.length; i += 4) {
			if (data[i] < 130 || data[i + 1] > 80 || data[i + 2] > 80) continue;
			if (i < data.length / 2) top++; else bottom++;
		}
		return { top, bottom };
	})()`);
	assert.ok(marker.top > 100 && marker.top > marker.bottom * 2, "Red marker must be above the horizon " + JSON.stringify(marker));
}
const key = async (key = "k", code = "KeyK") => {
	for (const type of ["keyDown", "keyUp"]) await b.send("Input.dispatchKeyEvent", {
		type, key, code, windowsVirtualKeyCode: key.toUpperCase().charCodeAt(0),
	});
};
try {
	await client.connect(new StdioClientTransport({ command: node, args: [command, "scene", "mcp", ...options] }));
	assert.equal((await call("status")).connected, false);
	const pending = await call("write", { source: initial.source, revision: initial.revision, frames: [0] });
	assert.equal(pending.preview.connected, false);
	assert.match(pending.preview.captureError, /Open/);
	await b.navigate(url);
	await waitFor(ready);
	const first = await cli("status");
	assert.equal(first.connected, true);
	assert.equal(first.revision, initial.revision);
	assert.equal(first.objects[0].name, "Cube");
	assert.equal(first.cuts[0].rail, true);
	const firstLoad = await b.evaluate("performance.timeOrigin");
	const before = await call("capture", { frame: 84 });
	assert.ok(before.jpeg && Buffer.from(before.jpeg, "base64").length > 800);
	assert.equal((await cli("status")).frame, first.frame, "capture is non-destructive");
	assert.equal(await b.evaluate("performance.timeOrigin"), firstLoad);
	await restoreCast(b);
	await waitFor(ready);
	const marker = await b.evaluate("performance.timeOrigin");
	await b.click('[data-node-id="character:char-1"] .hierarchy-row');
	await key("2", "Digit2");
	await waitFor("window.__cozyclay?.ikChains?.has('leftHand')");
	await b.evaluate("document.activeElement?.blur()");
	await key();
	assert.equal((await call("status")).characters[0].poseKeys, 1);
	const previous = await call("read");
	const edit = await call("edit", { revision: previous.revision, frames: [0, 84, 120, 239], inspect: ["Cube"],
		edits: [{ find: "0x232428", replace: "0x992211" }, { find: "shape.position.y = 0.5", replace: "shape.position.y = 0.75" }] });
	assert.equal(edit.preview?.error, undefined);
	assert.equal(edit.preview?.revision, edit.revision);
	assert.ok(edit.jpeg, edit.preview.captureError);
	const sheet = edit.preview.sheet;
	assert.equal(sheet.columns, 2);
	assert.deepEqual(sheet.measurements.map(m => m.frame), [0, 84, 120, 239]);
	assert.deepEqual(sheet.measurements[0].objects[0].center, [0, 0.75, 0]);
	assert.equal(sheet.measurements[0].objects[0].centerInFrame, true);
	assert.notDeepEqual(sheet.measurements[0].camera.position, sheet.measurements[1].camera.position);
	assert.equal(edit.preview.frame, first.frame, "sheet keeps the playhead");
	// Drop the next reply before it reaches the listener. A replay must
	// carry the same query ID and measurements even as the editor advances.
	await b.evaluate(`(() => {
		const send = window.fetch;
		let lost;
		window.fetch = function(url, opts) {
			if (url === "./reply") {
				if (!lost) { lost = opts.body; return Promise.reject(new TypeError("interrupted")); }
				window.__sameReply = lost === opts.body;
				window.fetch = send;
			}
			return send.apply(this, arguments);
		};
	})()`);
	const probe = await call("status", { frames: sheet.frames, inspect: ["Cube"] });
	assert.equal(await b.evaluate("window.__sameReply"), true);
	assert.equal(probe.jpeg, undefined);
	assert.deepEqual(probe.measurements, sheet.measurements, "geometry-only projection matches rendered shots");
	assert.deepEqual((await cli("status", ["--inspect", "Cube", "--frames", "0,84,120,239"])).measurements, probe.measurements);
	assert.equal((await call("status", { inspect: ["absent"] })).measurements[0].objects[0].state, "missing");
	const sheetFile = join(temp, "sheet.jpg");
	const plate = await cli("capture", ["--frames", "0,84,120,239", "--inspect", "three-id:cube", "--out", sheetFile]);
	assert.deepEqual(plate.measurements, sheet.measurements);
	assert.deepEqual(readFileSync(sheetFile), Buffer.from(edit.jpeg, "base64"));
	const after = await call("capture", { frame: 84 });
	assert.notEqual(after.jpeg, before.jpeg);
	const jpg = join(temp, "check.jpg");
	assert.equal((await cli("capture", ["--frame", "84", "--out", jpg])).frame, 84);
	assert.deepEqual(readFileSync(jpg), Buffer.from(after.jpeg, "base64"));
	const replacement = previous.source.replace('scene.add(shape,', `
		const copy = shape.clone(); copy.name = "Moon"; delete copy.userData.cozyId; copy.position.set(1.2, 1.45, 0);
		copy.material = new T.MeshBasicMaterial({ color: 0xff0000 });
		const core = shape.clone(); core.name = "core"; core.position.set(.2, 0, 0); core.scale.setScalar(.1);
		copy.add(core); scene.add(copy, shape,`)
		.replace("frames: 240", "frames: 144").replace("Orbit", "Camera move")
		.replace("cameraFrame(f)", "frame(f) { copy.position.x = 1.2 + f / 240; }, cameraFrame(f)");
	const written = await call("write", { revision: edit.revision, source: replacement, frames: [144] });
	assert.match(written.preview.captureError, /inside the timeline/);
	assert.equal(written.jpeg, undefined);
	assert.equal(written.revision, (await call("read")).revision, "failed capture keeps a valid edit");
	assert.equal(written.preview?.error, undefined);
	assert.equal(written.preview.frames, 144);
	assert.equal(written.preview.cuts[0].name, "Camera move");
	assert.ok(written.preview.objects.some(row => row.name === "Moon"));
	assert.deepEqual(written.preview.characters, edit.preview.characters);
	const motion = await call("status", { inspect: ["Moon"], frames: [120, 0, 60] });
	assert.deepEqual(motion.measurements.map(row => row.objects[0].center[0]), [1.7, 1.2, 1.45], "measure at requested time, not pivot");
	const detail = await call("status", { inspect: ["Moon/core", "three-Moon/0", "Moon/1"], frames: [60] });
	const [part, indexed, missing] = detail.measurements[0].objects;
	assert.deepEqual(part.center, [1.65, 1.45, 0]);
	assert.deepEqual(part.center, indexed.center);
	assert.deepEqual(indexed.size, [.1, .1, .1]);
	assert.equal(missing.state, "missing");
	assert.equal((await call("status")).frame, first.frame);
	const invalid = await client.callTool({ name: "scene_status", arguments: { inspect: ["Moon"], frames: [0, 144] } });
	assert.ok(invalid.isError);
	assert.match(invalid.content[0].text, /inside the timeline/);
	await upright((await call("capture", { frame: 0 })).jpeg);
	await waitFor("document.body.innerText.includes('Moon')");
	assert.equal(await b.evaluate("performance.timeOrigin"), marker, "no document reload");
	assert.equal(await b.evaluate("document.querySelector('.app').dataset.workflowMode"), "pose");
	const broken = await client.callTool({ name: "scene_write",
		arguments: { revision: written.revision, frames: [0], source: 'export default () => {throw new Error("broken scene")}' } });
	assert.ok(broken.isError);
	assert.match(broken.content[0].text, /broken scene/);
	assert.equal(readFileSync(file, "utf8"), replacement);
	assert.equal((await call("status")).revision, written.revision);
	assert.ok(await b.evaluate("document.body.innerText.includes('Moon')"), "last good scene survives broken code");
	// Exercise an ordinary file save without calling any agent method.
	writeFileSync(file, replacement.replace("Moon", "Comet"));
	await waitFor("document.body.innerText.includes('Comet') && !document.body.innerText.includes('Moon')");
	assert.equal((await call("status")).characters[0].poseKeys, 1);
	assert.equal(await b.evaluate("performance.timeOrigin"), marker);
	await b.navigate("about:blank");
	writeFileSync(file, replacement.replace("Moon", "Sun").replace("144", "192"));
	await b.navigate(url);
	await waitFor(ready);
	const restored = await cli("status");
	assert.equal(restored.frames, 192);
	assert.ok(restored.objects.some(row => row.name === "Sun"));
	assert.equal(restored.characters[0].poseKeys, 1);
	assert.equal(restored.cuts[0].rail, true);
	assert.equal(await b.evaluate("document.querySelectorAll('.agent-panel').length"), 0);
	assert.equal(await b.evaluate("fetch('./query',{method:'POST',headers:{'Content-Type':'application/json'},body:'{}'}).then(r=>r.status)"), 403);
	// The height control consumes pointerup. The editor must still finish its
	// history transaction, accept the next external edit and keep the raised rail.
	await waitFor("document.querySelectorAll('.tl-crane-knob').length >= 3");
	const shot = "JSON.parse(localStorage[Object.keys(localStorage).find(k => k.endsWith('cozyclay.scenes.v5'))]).scenes[0].shotDocument.shots[0]";
	const originalShot = await b.evaluate(shot);
	const { x, y } = await b.evaluate(`(() => {
		const r = document.querySelectorAll('.tl-crane-knob')[2].getBoundingClientRect();
		return { x: r.x + r.width / 2, y: r.y + r.height / 2 };
	})()`);
	await b.mouse("mouseMoved", { x, y });
	await b.mouse("mousePressed", { x, y, button: "left", buttons: 1, clickCount: 1 });
	for (let i = 1; i <= 6; i++) await b.mouse("mouseMoved", { x, y: y - 2 * i, button: "left", buttons: 1 });
	await b.mouse("mouseReleased", { x, y: y - 12, button: "left", buttons: 0, clickCount: 1 });
	await waitFor(`JSON.stringify(${shot}) !== ${JSON.stringify(JSON.stringify(originalShot))}`);
	const raised = await b.evaluate(shot);
	const updated = await call("edit", { revision: restored.revision, find: "0xced2d8", replace: "0x4fc59d" });
	assert.equal(updated.preview?.active, true, updated.preview?.error);
	assert.deepEqual(await b.evaluate(shot), raised);
	console.log("PASS CLI + MCP batches, contact sheets, animated world bounds, recovery, file watcher, closed-tab edits, IK keys and a hand-edited rail");
} finally {
	b.close();
	server.close();
	server.closeAllConnections();
	await client.close();
	rmSync(temp, { recursive: true, force: true });
}
