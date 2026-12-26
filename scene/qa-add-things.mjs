// node tools/run-qa.mjs --scene scene/qa-add-things.mjs
// A new thing appears where the user is looking, beside what stands there, whoever adds it: the + menu or an agent.
import assert from "node:assert/strict";
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { openSceneHost } from "../bin/scene/host.mjs";
import { serveScene } from "../bin/scene/serve.mjs";
import { cameraBrowser } from "../test/camera-browser-harness.mjs";

const folder = mkdtempSync(join(tmpdir(), "qa-add-")), file = join(folder, "content.js"), host = openSceneHost();
const b = await cameraBrowser();
let server;
try {
	host.ensureScene(file);
	server = await serveScene({ port: 0, file });
	const { port } = server.address(), run = host.openTools(), tool = (name, args = {}) => run({ file, port }, "scene_" + name, args);
	const press = async selector => { await b.click(selector); await b.afterPaint(); };
	// The room is one object around everything: it is not something to step aside from.
	const { revision } = await tool("read");
	await tool("edit", { revision, edits: [["scene.add(shape", 'const room = new T.Mesh(new T.BoxGeometry(30, 8, 30), new T.MeshStandardMaterial({ side: T.BackSide })); room.name = "Room"; room.position.y = 3.9; scene.add(room, shape']] });
	for (const [width, height] of [[1440, 900], [788, 598]]) {
		await b.send("Emulation.setDeviceMetricsOverride", { width, height, deviceScaleFactor: 1, mobile: false });
		await b.navigate(`http://127.0.0.1:${port}/scene/`);
		await b.waitFor("window.__cozyclay?.shotCam && document.querySelector('.hierarchy-row')");
		const before = new Set((await tool("status")).objects.map(row => row.id)), count = 12; // six shapes, Empty, Text, three lights, Effect
		for (let i = 0; i < count; i++) {
			await press("[data-testid=viewport-add]");
			await b.evaluate(`document.querySelectorAll('.add-object-menu [role=menuitem]')[${i}].dataset.qa = "next"`);
			await press("[data-qa=next]");
		}
		await tool("control", { steps: [{ action: "object.add", args: { kind: "cube" } }, { action: "object.add", args: { kind: "text" } }] });
		const added = (await tool("status")).objects.filter(row => !before.has(row.id));
		assert.equal(added.length, count + 2, "each one is there");
		for (const row of added) {
			const [x, y] = await b.evaluate(`(() => { const cam = window.__cozyclay.editorCam, at = cam.position.clone().set(${row.position}).project(cam); return at.z < 1 ? [at.x, at.y] : [9, 9]; })()`);
			assert.ok(Math.abs(x) < 1 && Math.abs(y) < 1, `${width}: ${row.name} is in view, not at ${[x, y]}`);
		}
		assert.equal(new Set(added.map(row => row.position.join())).size, added.length, "none on top of another: " + added.map(row => row.name + " " + row.position).join("; "));
		const named = await tool("control", { steps: [{ action: "object.add", args: { kind: "cube", placement: { x: 7, z: -7 } } }] });
		assert.deepEqual(named.objects.at(-1).position, [7, 0, -7], "a place that was asked for is kept");
		const { id } = (await tool("status")).objects.find(row => row.kind === "effect");
		await tool("control", { steps: [{ action: "object.update", args: { id, patch: { effect: { preset: "fire" } } } }] });
		await tool("control", { steps: (await tool("status")).objects.filter(row => !before.has(row.id)).map(row => ({ action: "object.remove", args: { objectId: row.id } })) });
	}
	// More than fit in one row go on behind it, still none inside another.
	await tool("control", { steps: Array.from({ length: 14 }, () => ({ action: "object.add", args: { kind: "cube" } })) });
	const cubes = (await tool("status")).objects.filter(row => row.kind === "cube").map(row => row.position);
	assert.ok(cubes.length >= 14);
	const inside = cubes.flatMap((a, i) => cubes.slice(i + 1).filter(c => Math.abs(a[0] - c[0]) < 0.99 && Math.abs(a[2] - c[2]) < 0.99).map(c => a + " / " + c));
	assert.deepEqual(inside, [], "each cube has a place of its own");
	console.log("PASS new things land in view, side by side, from the menu and from an agent");
} finally {
	b.close();
	server?.close();
	server?.closeAllConnections();
	host.dispose();
	rmSync(folder, { recursive: true, force: true });
}
