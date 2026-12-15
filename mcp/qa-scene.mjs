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
import { cameraBrowser } from "../test/camera-browser-harness.mjs";
import { serveScene } from "../bin/scene/serve.mjs";
import { initScene } from "../bin/scene/file.mjs";

const temp = mkdtempSync(join(tmpdir(), "scene bridge-"));
const file = join(temp, "content.js");
const initial = initScene(file);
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
async function waitFor(condition) {
	await b.arm(condition);
	await b.settled();
}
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
const key = async () => {
	for (const type of ["keyDown", "keyUp"]) await b.send("Input.dispatchKeyEvent", {
		type, key: "k", code: "KeyK", windowsVirtualKeyCode: 75,
	});
};
try {
	await client.connect(new StdioClientTransport({ command: node, args: [command, "scene", "mcp", ...options] }));
	assert.equal((await call("status")).connected, false);
	await b.navigate(url);
	await waitFor(ready);
	const first = await cli("status");
	assert.equal(first.connected, true);
	assert.equal(first.revision, initial.revision);
	assert.equal(first.objects[0].name, "Cube");
	assert.equal(first.cuts[0].rail, true);
	const marker = await b.evaluate("performance.timeOrigin");
	const before = await call("capture", { frame: 84 });
	assert.ok(before.jpeg && Buffer.from(before.jpeg, "base64").length > 800);
	assert.equal((await cli("status")).frame, first.frame, "capture is non-destructive");
	await b.click("[data-mode=pose]");
	await waitFor("window.__cozyclay?.ikChains?.has('leftHand')");
	await b.evaluate("document.activeElement?.blur()");
	await key();
	assert.equal((await call("status")).characters[0].poseKeys, 1);
	const previous = await call("read");
	const edit = await call("edit", { revision: previous.revision, find: "0x242629", replace: "0x992211" });
	assert.equal(edit.preview?.error, undefined);
	assert.equal(edit.preview?.revision, edit.revision);
	const after = await call("capture", { frame: 84 });
	assert.notEqual(after.jpeg, before.jpeg);
	const jpg = join(temp, "check.jpg");
	assert.equal((await cli("capture", ["--frame", "84", "--out", jpg])).frame, 84);
	assert.deepEqual(readFileSync(jpg), Buffer.from(after.jpeg, "base64"));
	const replacement = previous.source.replace('scene.add(shape,', 'const copy = shape.clone(); copy.name = "Moon"; copy.position.set(1.2, 1.45, 0); copy.material = new T.MeshBasicMaterial({ color: 0xff0000 }); scene.add(copy, shape,')
		.replace("frames: 240", "frames: 144").replace("Orbit", "Camera move");
	const written = await call("write", { revision: edit.revision, source: replacement });
	assert.equal(written.preview?.error, undefined);
	assert.equal(written.preview.frames, 144);
	assert.equal(written.preview.cuts[0].name, "Camera move");
	assert.ok(written.preview.objects.some(row => row.name === "Moon"));
	assert.deepEqual(written.preview.characters, edit.preview.characters);
	await upright((await call("capture", { frame: 0 })).jpeg);
	await waitFor("document.body.innerText.includes('Moon')");
	assert.equal(await b.evaluate("performance.timeOrigin"), marker, "no document reload");
	assert.equal(await b.evaluate("document.querySelector('.app').dataset.workflowMode"), "pose");
	const broken = await client.callTool({ name: "scene_write",
		arguments: { revision: written.revision, source: 'export default () => {throw new Error("broken scene")}' } });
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
	console.log("PASS CLI + MCP live preview, capture, in-place source edits, errors, file watcher, closed-tab edits, IK keys and a hand-edited rail");
} finally {
	b.close();
	server.close();
	server.closeAllConnections();
	await client.close();
	rmSync(temp, { recursive: true, force: true });
}
