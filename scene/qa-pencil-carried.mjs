// node tools/run-qa.mjs --scene scene/qa-pencil-carried.mjs
// A stroke drawn on a thing that moves goes with it: at another frame it is there to be drawn over, and a reload keeps it.
import assert from "node:assert/strict";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { openSceneHost } from "../bin/scene/host.mjs";
import { serveScene } from "../bin/scene/serve.mjs";
import { cameraBrowser, savedScene } from "../test/camera-browser-harness.mjs";

const module = `export default ({ THREE: T, scene, group, mesh }) => {
	scene.add(new T.HemisphereLight(0xffffff, 0x444444, 2));
	mesh(scene, new T.PlaneGeometry(100, 100).rotateX(-Math.PI / 2), new T.MeshStandardMaterial({ color: 0x333333 }));
	const cart = group({ id: "cart", name: "Cart" }), paint = new T.MeshStandardMaterial({ color: 0x884422 });
	mesh(cart, new T.BoxGeometry(3, 1, 2), paint, 0, 0.5, 0); mesh(cart, new T.BoxGeometry(1.4, 0.8, 1.6), paint, 0, 1.4, 0);
	const camera = new T.PerspectiveCamera(40, 16 / 9); camera.position.set(1, 5, 9); camera.lookAt(1, 0.5, 0);
	return { scene, camera, frames: 48, cuts: [{ name: "One", start: 0 }], frame(f) { cart.position.x = f * 0.05; } };
};`;
const folder = mkdtempSync(join(tmpdir(), "qa-carried-")), file = join(folder, "content.js"), host = openSceneHost();
const b = await cameraBrowser();
host.ensureScene(file);
writeFileSync(file, module);
const server = await serveScene({ port: 0, file, sceneId: "qa-carried" });
const strokes = `${savedScene}?.pencil ?? []`, open = "window.__cozyclay?.editorCam && document.querySelector('[data-testid=annotate]')";
try {
	await b.send("Emulation.setDeviceMetricsOverride", { width: 1440, height: 900, deviceScaleFactor: 1, mobile: false });
	await b.navigate(`http://127.0.0.1:${server.address().port}/scene/`);
	await b.waitFor(open);
	await b.click("[data-testid=annotate]");
	await b.waitFor("document.querySelector('.review-pencil-bar')");
	const at = ([x, y, z]) => b.evaluate(`(() => {
		const cam = window.__cozyclay.editorCam, r = document.querySelector(".vp-main").getBoundingClientRect(), p = cam.position.clone().set(${x}, ${y}, ${z}).project(cam);
		return { x: r.x + (1 + p.x) * r.width / 2, y: r.y + (1 - p.y) * r.height / 2 };
	})()`);
	async function draw(places) {
		const corners = await Promise.all(places.map(at));
		await b.mouse("mouseMoved", corners[0]);
		await b.mouse("mousePressed", { ...corners[0], button: "left", buttons: 1, clickCount: 1 });
		for (let i = 1; i < corners.length; i++) {
			const [a, c] = [corners[i - 1], corners[i]], n = Math.ceil(Math.hypot(c.x - a.x, c.y - a.y) / 6);
			for (let k = 1; k <= n; k++) await b.mouse("mouseMoved", { x: a.x + (c.x - a.x) * k / n, y: a.y + (c.y - a.y) * k / n, button: "left", buttons: 1 });
		}
		await b.mouse("mouseReleased", { ...corners.at(-1), button: "left", buttons: 0, clickCount: 1 });
		await b.afterPaint();
	}
	const frame = async (f) => { await b.evaluate(`window.__cozyclay.setFrame(${f})`); await b.waitFor(`window.__cozyclay.tlFrame === ${f}`); await b.afterPaint(); };
	await frame(0);

	// Down from the top of the cart over the step to its front edge.
	await draw([[0, 1.8, -0.5], [0, 1.8, 0.7], [0, 1, 0.9], [0.9, 1, 0.9]]);
	const [drawn] = await b.sample(strokes, "value.length === 1");
	assert.equal(drawn.on.at[0], "three-id:cart", "it belongs to the cart");
	const box = ([x, y, z], [cx, cy, cz], [w, h, d]) => Math.hypot(Math.max(0, Math.abs(x - cx) - w / 2), Math.max(0, Math.abs(y - cy) - h / 2), Math.max(0, Math.abs(z - cz) - d / 2));
	const off = (p, moved = 0) => Math.min(box(p, [moved, 0.5, 0], [3, 1, 2]), box(p, [moved, 1.4, 0], [1.4, 0.8, 1.6]));
	assert.ok(Math.max(...drawn.points.map((p) => off(p))) < 0.1, "and lies on it, step and all");

	// Two metres on, a part of it is drawn over where it is now.
	await frame(40);
	const there = drawn.points.map(([x, y, z]) => [x + 2, y, z]), third = Math.floor(there.length / 3);
	await draw([there[third], there[third * 2]]);
	const [again] = await b.sample(strokes, `value.length === 1 && value[0].id !== ${JSON.stringify(drawn.id)}`);
	assert.ok(Math.abs(again.points[0][0] - there[0][0]) < 0.01, "the whole line stands where the cart is: " + again.points[0][0]);
	assert.ok(Math.abs(again.on.rest[12] - drawn.on.rest[12] - 2) < 1e-3, "and goes on from there");
	await b.key("z", 4);
	await b.sample(strokes, `value[0]?.id === ${JSON.stringify(drawn.id)}`);

	await b.navigate(`http://127.0.0.1:${server.address().port}/scene/`);
	await b.waitFor(open);
	assert.deepEqual((await b.sample(strokes, "value.length === 1"))[0].on, drawn.on);
	console.log("PASS a stroke lies on a cart with a step in it, goes with it, and can be drawn over there");
} finally {
	b.close();
	host.dispose();
	server.close();
	server.closeAllConnections();
	rmSync(folder, { recursive: true, force: true });
}
