// node tools/run-qa.mjs --scene scene/qa-object-ride.mjs
// The path of an object is drawn and shaped as the camera's rail is: its height and speed curves stand in the timeline,
// go out live as one step of the history, and its dots move over the floor in the 3D view.
import assert from "node:assert/strict";
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { openSceneHost } from "../bin/scene/host.mjs";
import { serveScene } from "../bin/scene/serve.mjs";
import { cameraBrowser, savedScene } from "../test/camera-browser-harness.mjs";

const folder = mkdtempSync(join(tmpdir(), "qa-ride-")), host = openSceneHost(), file = join(folder, "content.js");
host.ensureScene(file);
const server = await serveScene({ port: 0, file });
const b = await cameraBrowser();
const settle = async () => { await b.afterPaint(); await b.afterPaint(); };
const number = (id) => b.evaluate(`Number(document.querySelector('[data-testid=${id}]')?.value)`);
const has = (selector) => b.evaluate(`!!document.querySelector(${JSON.stringify(selector)})`);
const undo = async () => { await b.key("z", 4); await settle(); };
const knobs = () => b.evaluate("document.querySelectorAll('.tl-object-ride .tl-crane-knob').length");
const path = `(${savedScene}?.objects ?? []).find((row) => row.path)?.path`;
const mouse = async (type, x, y) => {
	await b.mouse(type, { x, y, button: "left", buttons: type === "mouseReleased" ? 0 : 1, clickCount: 1 });
	await settle();
};
const box = (selector, index = 0) => b.evaluate(`(() => { const r = document.querySelectorAll(${JSON.stringify(selector)})[${index}].getBoundingClientRect(); return { x: r.x, y: r.y, w: r.width, h: r.height }; })()`);
const middle = ({ x, y, w, h }) => [x + w / 2, y + h / 2];
const type = async (id, text) => {
	await b.click(`[data-testid=${id}]`);
	await b.evaluate(`document.querySelector('[data-testid=${id}]').select()`);
	await b.send("Input.insertText", { text });
	for (const key of ["rawKeyDown", "keyUp"]) await b.send("Input.dispatchKeyEvent", { type: key, key: "Enter", code: "Enter", windowsVirtualKeyCode: 13 });
	await b.evaluate("document.activeElement?.blur()");
	await settle();
};
try {
	await b.send("Emulation.setDeviceMetricsOverride", { width: 1440, height: 900, deviceScaleFactor: 1, mobile: false });
	await b.navigate(`http://127.0.0.1:${server.address().port}/scene/`);
	await b.waitFor("window.__cozyclay?.shotCam && document.querySelector('.hierarchy-row')");
	await b.click('[data-node-id^="object:"] .hierarchy-row');
	await b.waitFor("document.querySelector('[data-testid=scene-path-action]')");
	assert.equal(await has(".tl-ride-row"), false, "nothing to ride yet");

	// Drawn as a rail is: press the tool, sweep over the floor. The curves come up in the timeline by themselves.
	await b.click("[data-testid=scene-path-action]");
	await b.drag({ x: 430, y: 520 }, 420, 60);
	await b.sample(path, "value?.points.length > 1");
	await b.waitFor("document.querySelectorAll('.tl-ride-row[data-ride-of=object]').length === 2 && document.querySelector('.tl-object-ride .sg-shot.speed')");
	assert.equal(await knobs(), 2, "its two ends");
	const start = await number("path-height");
	console.log("PASS a drawn path brings its height and speed curves");

	// Height: a click on the line adds a point, a drag goes out at every move and is one step, Escape takes it back.
	const lane = await box(".tl-object-ride .sg-shot.height"), at = [lane.x + lane.w / 2, lane.y + lane.h / 2];
	await b.mouse("mouseMoved", { x: at[0], y: at[1] });
	await mouse("mousePressed", ...at);
	await mouse("mouseReleased", ...at);
	assert.equal(await knobs(), 3, "a click on the line adds a point");
	assert.ok(await has("[data-testid=path-point-remove]"), "it is picked");
	const [kx, ky] = middle(await box(".tl-object-ride .tl-crane-knob", 1));
	const lift = async (moves) => {
		await mouse("mousePressed", kx, ky);
		const seen = [];
		for (const dy of moves) { await mouse("mouseMoved", kx, ky + dy); seen.push(await number("path-height")); }
		return seen;
	};
	const seen = await lift([-8, -16, -24]);
	assert.ok(seen.every((height, i) => height > (i ? seen[i - 1] : start)), "it rises with the hand: " + JSON.stringify([start, seen]));
	await mouse("mouseReleased", kx, ky - 24);
	assert.equal(await number("path-height"), seen[2], "no jump on letting go");
	const lifted = await b.sample(path, `Math.max(...value.points.map(point => point.y)) > ${start} + .1`);
	assert.ok(Math.abs(lifted.points[0].y - start) < 0.01 && Math.abs(lifted.points.at(-1).y - start) < 0.01, "the ends stay where they were");
	await undo();
	assert.equal(await number("path-height"), start, "one undo takes the whole drag back");
	await lift([-10, -20]);
	await b.escape();
	await settle();
	assert.equal(await number("path-height"), start, "Escape gives the drag up");
	await mouse("mouseReleased", kx, ky - 20);
	assert.equal(await number("path-height"), start);
	assert.equal(await knobs(), 3, "and nothing else");
	console.log("PASS the height curve: a point more, live, one step, given up");

	// The numbers beside them, typed.
	await type("path-height", "1.25");
	assert.equal(await number("path-height"), 1.25, "this point's height");
	const slow = await number("path-speed");
	await type("path-speed", String(slow * 2));
	assert.ok(Math.abs(await number("path-speed") - slow * 2) < 0.02, "twice as fast");
	const share = async () => (await box(".tl-object-ride .tl-crane-knob", 2)).x - (await box(".tl-object-ride .tl-crane-knob", 0)).x;
	assert.ok(Math.abs(await share() / lane.w - 0.5) < 0.05, "it arrives in half the film");
	await undo();
	assert.ok(Math.abs(await number("path-speed") - slow) < 0.01);

	// Speed over the way.
	const speed = await box(".tl-object-ride .sg-shot.speed");
	await b.drag({ x: speed.x + speed.w * 0.3, y: speed.y + speed.h / 2 }, 0, -10);
	await settle();
	assert.ok(await has("[data-testid=path-speed-reset]"), "the speed has a shape");
	await undo();
	assert.equal(await has("[data-testid=path-speed-reset]"), false, "one undo makes it even again");
	console.log("PASS the numbers and the speed curve");

	// The dot in the 3D view: over the floor, at the height it has.
	const screen = (index) => b.evaluate(`(() => {
		const path = ${path}, points = path.points, end = points[${index} < 0 ? points.length - 1 : ${index}], camera = window.__cozyclay.editorCam;
		const Vector = camera.position.constructor, spot = new Vector(end.x, end.y, end.z).project(camera), pane = document.querySelector('canvas').getBoundingClientRect();
		return [pane.x + (spot.x + 1) / 2 * pane.width, pane.y + (1 - spot.y) / 2 * pane.height];
	})()`);
	await b.sample(path, "Math.max(...value.points.map(point => point.y)) > 1.2");
	const before = await b.evaluate(path), [ex, ey] = await screen(-1);
	await mouse("mousePressed", ex, ey);
	for (const step of [8, 20, 40]) await mouse("mouseMoved", ex + step, ey + step / 2);
	await mouse("mouseReleased", ex + 40, ey + 20);
	const after = await b.sample(path, `Math.abs(value.points.at(-1).x - ${before.points.at(-1).x}) > .02`);
	assert.ok(Math.abs(after.points.at(-1).y - before.points.at(-1).y) < 1e-6, "a dot dragged in the view stays at its height");
	await undo();
	await b.sample(path, `Math.abs(value.points.at(-1).x - ${before.points.at(-1).x}) < 1e-6`);
	console.log("PASS a dot moves over the floor");

	// Details: a view to edit it in, and back; how it leans at the picked dot.
	const eye = () => b.evaluate("window.__cozyclay.editorCam.position.toArray()");
	const home = await eye(), far = (p, q) => Math.hypot(...p.map((value, i) => value - q[i]));
	const still = async () => { // it glides there
		for (let was = await eye(), now; ; was = now) {
			for (let i = 0; i < 6; i++) await b.afterPaint();
			now = await eye();
			if (far(now, was) < 1e-6) return now;
		}
	};
	await b.click("[data-testid=scene-edit-path]");
	assert.ok(far(await still(), home) > 0.5, "the editor goes to the path");
	await b.click("[data-testid=scene-edit-path]");
	assert.ok(far(await still(), home) < 1e-3, "and comes back");
	assert.equal(await b.evaluate("document.querySelector('[data-testid=scene-edit-path]').getAttribute('aria-pressed')"), "false");

	// Another selection takes the curves away; without its path the object has none.
	await b.click('[data-node-id="camera"] .hierarchy-row');
	await settle();
	assert.equal(await has(".tl-object-ride"), false, "the camera is picked: no object's curves");
	await b.click('[data-node-id^="object:"] .hierarchy-row');
	await b.waitFor("document.querySelector('.tl-object-ride')");
	await b.click("[data-testid=scene-path-options]");
	await b.click(".path-options .danger");
	await b.waitFor("!document.querySelector('.tl-object-ride')");
	assert.equal(await has(".tl-ride-row"), false);
	await undo();
	await b.waitFor("document.querySelector('.tl-object-ride')");
	console.log("PASS the edit view, other selections, delete and undo");
} finally {
	b.close();
	host.dispose();
	server.close();
	server.closeAllConnections();
	rmSync(folder, { recursive: true, force: true });
}
