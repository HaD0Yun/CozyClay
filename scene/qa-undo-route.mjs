// node tools/run-qa.mjs --scene scene/qa-undo-route.mjs
// Undo from a field that keeps focus, undo of a moved shot, and a travel path drawn in the 3D view, copied and deleted.
import assert from "node:assert/strict";
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { openSceneHost } from "../bin/scene/host.mjs";
import { serveScene } from "../bin/scene/serve.mjs";
import { cameraBrowser, savedScene } from "../test/camera-browser-harness.mjs";

const folder = mkdtempSync(join(tmpdir(), "qa-undo-")), host = openSceneHost(), file = join(folder, "content.js");
host.ensureScene(file);
const server = await serveScene({ port: 0, file });
const b = await cameraBrowser();
const objects = `(${savedScene}?.objects ?? [])`, shots = `(${savedScene}?.shotDocument?.shots ?? [])`;
const chord = async (key, code, keyCode, modifiers = 4) => {
	for (const type of ["rawKeyDown", "keyUp"]) await b.send("Input.dispatchKeyEvent", { type, key, code, modifiers, windowsVirtualKeyCode: keyCode });
	await b.afterPaint();
};
const undo = () => chord("z", "KeyZ", 90);
// where the object is drawn, not what its record says
const drawn = (id) => b.evaluate(`window.__cclayPropWorld?.[${JSON.stringify(id)}]`);
try {
	await b.send("Emulation.setDeviceMetricsOverride", { width: 1440, height: 900, deviceScaleFactor: 1, mobile: false });
	await b.navigate(`http://127.0.0.1:${server.address().port}/scene/`);
	await b.waitFor("window.__cozyclay?.shotCam && document.querySelector('.hierarchy-row')");
	const cube = await b.evaluate("document.querySelector('[data-node-id^=\"object:\"]').dataset.nodeId.slice(7)");
	const row = `[data-node-id="object:${cube}"] .hierarchy-row`;

	// Enter commits and keeps the focus: undo then belongs to the scene, while typing it stays the field's own.
	await b.click(row);
	const field = "[data-qa=position-x]", shown = "[...document.querySelectorAll('.v2-details-number-field input')].find((input) => input.offsetWidth)";
	await b.waitFor(shown);
	await b.evaluate(`${shown}.dataset.qa = 'position-x'`);
	const start = await b.evaluate(`document.querySelector('${field}').value`);
	await b.click(field);
	await b.send("Input.insertText", { text: "2" });
	await undo();
	assert.equal(await b.evaluate(`document.activeElement === document.querySelector('${field}')`), true, "undo while typing stays in the field");
	await b.send("Input.insertText", { text: "2" });
	await chord("Enter", "Enter", 13, 0);
	await b.sample(objects, `value.some(row => row.id === ${JSON.stringify(cube)} && row.x !== ${Number(start)})`);
	await undo();
	assert.equal(Number(await b.evaluate(`document.querySelector('${field}').value`)), Number(start), "undo after Enter takes the value back");

	// A route drawn on the floor of the 3D view carries the cube; a copy stands beside it; without it the cube is home.
	const home = await drawn(cube);
	await b.click("[data-testid=scene-path-action]");
	await b.drag({ x: 430, y: 520 }, 400, 70);
	await b.sample(objects, "value.some(row => row.path?.points.length > 1)");
	const away = await drawn(cube);
	assert.ok(Math.hypot(away.x - home.x, away.z - home.z) > 0.5, "the cube stands on its route");
	await b.evaluate("document.activeElement?.blur()");
	await chord("d", "KeyD", 68);
	const [original, copy] = (await b.sample(objects, "value.filter(row => row.path).length === 2")).filter((entry) => entry.path);
	assert.ok(Math.abs(copy.path.points[0].x - original.path.points[0].x - 0.5) < 1e-6, "the copy's route is beside the original's");
	await undo();
	await undo();
	await b.sample(objects, "!value.some(row => row.path)");
	const back = await drawn(cube);
	assert.ok(Math.hypot(back.x - home.x, back.z - home.z) < 1e-6, "the cube is drawn at home again");

	// Undo of a moved shot takes the playhead back with it.
	await b.click(".tl-track-add.cut");
	await b.sample(shots, "value.length === 1");
	const block = await b.centre(".tl-shot-block .tl-shot-label");
	await b.drag(block, 200, 0);
	await b.sample(shots, "value[0].startFrame > 39");
	await b.waitFor("window.__cozyclay.tlFrame > 39");
	await b.evaluate("document.activeElement?.blur()");
	await undo();
	await b.sample(shots, "value[0].startFrame === 0");
	assert.ok(await b.evaluate("window.__cozyclay.tlFrame") <= 39, "the playhead is on the shot again");
	console.log("PASS undo from a committed field, travel path in the 3D view, copy, undo, and a moved shot");
} finally {
	b.close();
	host.dispose();
	server.close();
	server.closeAllConnections();
	rmSync(folder, { recursive: true, force: true });
}
