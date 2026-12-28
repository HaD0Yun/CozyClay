// node tools/run-qa.mjs --scene scene/qa-pencil-round.mjs
// The pencil in the page: a zigzag winds round a pillar, a click turns one crossing over, a wheel does so while it is drawn,
// Shift misses the pillar, a line drawn over another takes its place, and every one of them is one step of the history.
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
	mesh(group({ id: "pillar", name: "Pillar" }), new T.CylinderGeometry(0.5, 0.5, 3, 48), new T.MeshStandardMaterial({ color: 0x884422 }), 0, 1.5, 0);
	const camera = new T.PerspectiveCamera(40, 16 / 9); camera.position.set(0, 1.5, 8); camera.lookAt(0, 1.5, 0);
	return { scene, camera, frames: 48, cuts: [{ name: "One", start: 0 }], frame() {} };
};`;
const folder = mkdtempSync(join(tmpdir(), "qa-pencil-")), file = join(folder, "content.js"), host = openSceneHost();
const b = await cameraBrowser();
host.ensureScene(file);
writeFileSync(file, module);
const server = await serveScene({ port: 0, file, sceneId: "qa-pencil" });
const pencil = () => b.evaluate(`${savedScene}?.pencil ?? []`);
const undo = async () => { await b.key("z", 4); await b.afterPaint(); };
const count = async (n) => { await b.sample(`(${savedScene}?.pencil ?? []).length`, `value === ${n}`); return pencil(); };
// The one stroke there is, once it is another than `old`.
const other = async (old) => { await b.sample(`${savedScene}?.pencil ?? []`, `value.length === 1 && value[0].id !== ${JSON.stringify(old.id)}`); return (await pencil())[0]; };
try {
	await b.send("Emulation.setDeviceMetricsOverride", { width: 1440, height: 900, deviceScaleFactor: 1, mobile: false });
	await b.navigate(`http://127.0.0.1:${server.address().port}/scene/`);
	await b.waitFor("window.__cozyclay?.editorCam && document.querySelector('[data-testid=annotate]')");
	await b.click("[data-testid=annotate]");
	await b.waitFor("document.querySelector('.review-pencil-bar')");
	const eye = await b.pose("editorCam");
	const at = (x, y, z = 0) => b.evaluate(`(() => {
		const cam = window.__cozyclay.editorCam, r = document.querySelector(".vp-main").getBoundingClientRect(), p = cam.position.clone().set(${x}, ${y}, ${z}).project(cam);
		return { x: r.x + (1 + p.x) * r.width / 2, y: r.y + (1 - p.y) * r.height / 2 };
	})()`);
	// To the side as the editor's camera sees it, `wide` metres from the middle of the pillar.
	const side = Math.hypot(eye.pos.x, eye.pos.z), beside = (wide, y) => at(eye.pos.z / side * wide, y, -eye.pos.x / side * wide);
	const before = (p) => (p[0] * eye.pos.x + p[2] * eye.pos.z) / side; // how far in front of the pillar's middle
	async function draw(corners, { modifiers = 0, during } = {}) {
		await b.mouse("mouseMoved", corners[0]);
		await b.mouse("mousePressed", { ...corners[0], button: "left", buttons: 1, clickCount: 1, modifiers });
		for (let i = 1; i < corners.length; i++) {
			const [a, c] = [corners[i - 1], corners[i]], n = Math.ceil(Math.hypot(c.x - a.x, c.y - a.y) / 10);
			for (let k = 1; k <= n; k++) await b.mouse("mouseMoved", { x: a.x + (c.x - a.x) * k / n, y: a.y + (c.y - a.y) * k / n, button: "left", buttons: 1, modifiers });
		}
		await during?.();
		await b.mouse("mouseReleased", { ...corners.at(-1), button: "left", buttons: 0, clickCount: 1, modifiers });
		await b.afterPaint();
	}
	// Where the line crosses the middle of the pillar, in the order it was drawn: in front (1) or behind (-1).
	const sides = ({ points }) => {
		const across = (p) => (p[0] * eye.pos.z - p[2] * eye.pos.x) / side, out = [];
		for (let i = 1; i < points.length; i++) if (across(points[i - 1]) * across(points[i]) <= 0) out.push(Math.sign(before(points[i])));
		return out;
	};
	const zigzag = await Promise.all([[-1, 2.4], [1, 2.1], [-1, 1.8], [1, 1.5]].map(([wide, y]) => beside(wide, y)));
	await draw(zigzag);
	const [wound] = await count(1);
	assert.deepEqual(sides(wound), [1, -1, 1], "front, behind, front");
	assert.ok(wound.points.every((p) => Math.hypot(p[0], p[2]) > 0.5), "round the pillar, not through it");
	console.log("PASS a zigzag winds round the pillar");

	// A click on the crossing that is behind brings it to the front. Undo puts it back, and it can be clicked again.
	const crossing = { x: (zigzag[1].x + zigzag[2].x) / 2, y: (zigzag[1].y + zigzag[2].y) / 2 };
	const click = async (spot) => { await b.mouse("mousePressed", { ...spot, button: "left", buttons: 1, clickCount: 1 }); await b.mouse("mouseReleased", { ...spot, button: "left", buttons: 0, clickCount: 1 }); await b.afterPaint(); };
	for (let round = 0; round < 2; round++) {
		await click(crossing);
		const turned = await other(wound);
		assert.deepEqual(sides(turned), [1, 1, 1], "all in front");
		await undo();
		const back = await other(turned);
		assert.deepEqual([back.id, sides(back)], [wound.id, [1, -1, 1]]);
	}
	await undo();
	await count(0);
	console.log("PASS a click turns a crossing over, one step of the history each");

	// While it is drawn: two fingers move the last crossing, and Shift misses the pillar.
	const half = zigzag.slice(0, 3);
	await draw(half, { during: async () => { await b.mouse("mouseWheel", { ...half[2], deltaX: 0, deltaY: -60 }); await b.afterPaint(); } });
	assert.deepEqual(sides((await count(1))[0]), [1, 1], "the second crossing was pulled to the front");
	assert.deepEqual((await b.pose("editorCam")).pos, eye.pos, "and the view stayed");
	await undo();
	await count(0);
	await draw([await beside(-1, 1), await beside(1, 0.8)], { modifiers: 8 });
	const [missed] = await count(1);
	assert.ok(missed.points.every((p) => p[1] < 0.05 && before(p) < 0), "with Shift it lies on the ground behind");
	await undo();
	await count(0);
	console.log("PASS two fingers and Shift while drawing");

	// Drawn over a part of a line: that part is replaced, the rest stays.
	const base = await Promise.all([[1.6, 0.6], [3, 0.6]].map(([wide, y]) => beside(wide, y)));
	await draw(base);
	const [plain] = await count(1), third = { x: base[0].x + (base[1].x - base[0].x) / 3, y: base[0].y }, two = { x: base[0].x + (base[1].x - base[0].x) * 2 / 3, y: base[0].y };
	await draw([third, { x: (third.x + two.x) / 2, y: third.y + 24 }, two]);
	const redrawn = await other(plain);
	assert.deepEqual([redrawn.points[0], redrawn.points.at(-1)], [plain.points[0], plain.points.at(-1)], "its ends stay");
	assert.notDeepEqual(redrawn.points, plain.points);
	const step = (points) => Math.max(...points.slice(1).map((p, i) => Math.hypot(...p.map((v, k) => v - points[i][k]))));
	assert.ok(step(redrawn.points) < 0.5, "and it hangs together: " + step(redrawn.points));
	await undo();
	assert.equal((await other(redrawn)).id, plain.id);
	console.log("PASS a part drawn over is replaced");
} finally {
	b.close();
	host.dispose();
	server.close();
	server.closeAllConnections();
	rmSync(folder, { recursive: true, force: true });
}
