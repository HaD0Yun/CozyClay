// node tools/run-qa.mjs --scene scene/qa-carried-still.mjs
// Nothing in this module moves by itself. A thing put on another goes with it along a path, on the very frame asked for.
import assert from "node:assert/strict";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { openSceneHost } from "../bin/scene/host.mjs";
import { serveScene } from "../bin/scene/serve.mjs";
import { cameraBrowser } from "../test/camera-browser-harness.mjs";

const folder = mkdtempSync(join(tmpdir(), "qa-carried-")), file = join(folder, "content.js"), host = openSceneHost();
host.ensureScene(file);
writeFileSync(file, `export default ({ THREE: T, scene, group, mesh }) => {
	const paint = new T.MeshStandardMaterial(), box = new T.BoxGeometry();
	mesh(group({ id: "car", name: "Car" }), box, paint, 0, 0.5, 0, 2, 1, 1);
	mesh(group({ id: "crate", name: "Crate" }, scene, 0, 1, 0), box, paint, 0, 0.3, 0, 0.6, 0.6, 0.6);
	const camera = new T.PerspectiveCamera(40, 16 / 9);
	camera.position.set(6, 7, 11);
	return { scene, camera, frames: 96, cuts: [{ name: "One", start: 0 }] };
};`);
const server = await serveScene({ port: 0, file }), port = server.address().port, b = await cameraBrowser();
const tool = (name, args = {}) => host.openTools()({ file, port }, "scene_" + name, args);
try {
	await b.navigate(`http://127.0.0.1:${port}/scene/`);
	await b.waitFor("window.__cozyclay?.shotCam && document.querySelector('.hierarchy-row')");
	const { objects } = await tool("status"), id = (name) => objects.find((row) => row.name === name).id;
	const path = { points: [{ x: -4, y: 0, z: 2 }, { x: 0, y: 0, z: 0 }, { x: 4, y: 0, z: 3 }] };
	await tool("control", { steps: [{ action: "object.group", args: { children: [id("Crate")], parent: id("Car") } }, { action: "object.update", args: { id: id("Car"), patch: { path } } }] });
	const { measurements } = await tool("status", { inspect: ["Car", "Crate"], frames: [0, 48, 95] });
	assert.equal(measurements.length, 3);
	for (const { frame, objects: [car, crate] } of measurements) {
		for (const axis of [0, 2]) assert.ok(Math.abs(car.center[axis] - crate.center[axis]) < 0.01, `frame ${frame}: the crate stands on the car: ${car.center} and ${crate.center}`);
	}
	assert.ok(measurements[2].objects[0].center[0] - measurements[0].objects[0].center[0] > 7.9, "and they do travel");
	console.log("PASS a carried thing is on its carrier at every measured frame");
} finally {
	b.close();
	server.close();
	server.closeAllConnections();
	rmSync(folder, { recursive: true, force: true });
}
