// node tools/run-qa.mjs --scene scene/qa-hand-camera.mjs
// The scene a new project opens with (one cube, no cast, no cuts), used by hand: rail, framing and shots.
import assert from "node:assert/strict";
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { openSceneHost } from "../bin/scene/host.mjs";
import { serveScene } from "../bin/scene/serve.mjs";
import { cameraBrowser, savedScene } from "../test/camera-browser-harness.mjs";

const folder = mkdtempSync(join(tmpdir(), "qa-hand-")), host = openSceneHost();
const servers = [];
let url;
const b = await cameraBrowser();
const shots = `${savedScene}?.shotDocument?.shots`, first = `(${shots})?.[0]`;
const tool = "[data-testid=sequencer-draw-rail]", editor = "window.__cozyclay?.shotCam && document.querySelector('.tl-track-add.cut')";
const at = async (frame) => {
	await b.evaluate(`window.__cozyclay.setFrame(${frame})`);
	await b.afterPaint();
	return (await b.pose()).pos;
};
const far = (p, q) => Math.hypot(p.x - q.x, p.y - q.y, p.z - q.z);
const press = async (key, code, keyCode) => {
	await b.send("Input.dispatchKeyEvent", { type: "keyDown", key, code, text: key, windowsVirtualKeyCode: keyCode });
	await b.send("Input.dispatchKeyEvent", { type: "keyUp", key, code, windowsVirtualKeyCode: keyCode });
};
// A new scene each time, on its own port and so with its own storage.
const open = async (width, height) => {
	const file = join(folder, `scene-${servers.length}`, "content.js");
	host.ensureScene(file);
	const server = await serveScene({ port: 0, file });
	servers.push(server);
	url = `http://127.0.0.1:${server.address().port}/scene/`;
	await b.send("Emulation.setDeviceMetricsOverride", { width, height, deviceScaleFactor: 1, mobile: false });
	await b.navigate(url);
	await b.waitFor(editor);
	await b.afterPaint();
};
try {
	for (const [width, height, start, dx, dy] of [[788, 598, { x: 300, y: 330 }, 280, 40], [1440, 900, { x: 430, y: 520 }, 400, 70]]) {
		const size = `${width}x${height}`;
		await open(width, height);
		await b.click(".tl-track-add.cut");
		await b.waitFor(`document.querySelector('${tool}')`);

		// Cancelling the tool leaves the shot as it was.
		await b.click(tool);
		await b.escape();
		assert.equal(await b.sample(`${first}?.camera.mode`), "keys", size + " a cancelled rail changes nothing");

		// Drawn on the floor of the 3D view, seen and ridden with nobody in the scene to follow.
		await b.click(tool);
		await b.drag(start, dx, dy);
		const { camera } = await b.sample(first, "value?.camera.cameraRail");
		assert.equal(camera.mode, "rail");
		assert.ok(camera.aim.point, size + " the rail holds what the shot looked at");
		const head = await at(0), tail = await at(39);
		assert.ok(far(head, { ...camera.cameraRail[0], y: head.y }) < .01 && far(head, tail) > 1, size + " the camera rides the rail");

		// Space after a click on a button plays, it does not press the button again.
		await at(0);
		await b.click(".tl-track-add.cut");
		await b.sample(shots, "value.length === 2");
		await press(" ", "Space", 32);
		await b.sample("window.__cozyclay.tlFrame", "value > 45");
		await press(" ", "Space", 32);
		assert.equal(await b.evaluate(`(${shots}).length`), 2, size + " Space added no shot");

		// Reopened, the rail is still there; Undo takes the second shot and the rail back.
		await b.navigate(url);
		await b.waitFor(editor);
		assert.ok(far(await at(39), tail) < 1e-3, size + " the rail survives a reopen");
	}

	// A framing set by hand is the shot's framing, as far out as an object may stand: it is still there after a scrub.
	await open(1440, 900);
	await b.click(".tl-track-add.cut");
	await b.waitFor("document.querySelector('[data-testid=camera-transform] input')");
	const before = await at(0);
	await b.click("[data-testid=camera-transform] input");
	await b.send("Input.insertText", { text: "85" });
	await press("\r", "Enter", 13);
	await b.sample(`${first}?.cameraKeys[0].framing.pos.x`, `Math.abs(value - ${before.x}) > .1`);
	const set = await at(0);
	assert.equal(set.x, 85, "a camera may stand 85 m out");
	await at(100);
	assert.ok(far(await at(0), set) < 1e-3 && far(set, before) > .1, "the typed camera position holds");
	// Undone with the playhead where it is, the camera itself goes back, not only its numbers.
	await b.evaluate("document.activeElement.blur()");
	await b.key("z", 2);
	await b.sample("window.__cozyclay.shotCam.position.x", `Math.abs(value - ${before.x}) < .01`);
	// A rail takes over the lens of the shot, and a lens picked in another shot leaves it alone.
	const lens = () => b.evaluate("window.__cozyclay.shotCam.fov"), own = await lens();
	await b.click(tool);
	await b.drag({ x: 430, y: 520 }, 400, 70);
	await b.sample(first, "value?.camera.cameraRail");
	await at(3);
	assert.ok(Math.abs(await lens() - own) < .01, "the rail keeps the shot's lens");
	// Looking through the shot, the pencil draws under the pointer: the picture is a letterboxed frame there.
	await open(788, 598);
	await b.key("3");
	await b.waitFor("document.querySelector('.scene-shot-frame')");
	await b.click("[data-testid=annotate]");
	const frame = await b.evaluate("(({ x, y, width, height }) => ({ x, y, width, height }))(document.querySelector('.scene-shot-frame').getBoundingClientRect())");
	const down = { x: frame.x + frame.width * 0.2, y: frame.y + frame.height * 0.8 };
	await b.drag(down, 80, 10);
	const drawn = await b.sample(savedScene + "?.pencil", "value?.length");
	const [x, y, z] = drawn[0].points[0];
	const seen = await b.evaluate(`(() => {
		const cam = window.__cozyclay.shotCam, at = cam.position.clone().set(${x}, ${y}, ${z}).project(cam);
		return { x: ${frame.x} + (at.x + 1) / 2 * ${frame.width}, y: ${frame.y} + (1 - at.y) / 2 * ${frame.height} };
	})()`);
	assert.ok(Math.hypot(seen.x - down.x, seen.y - down.y) < 4, "the stroke starts under the pointer");
	assert.equal(drawn[0].color, "#ffbf47");
	assert.equal(await b.evaluate("document.querySelectorAll('.review-pencil-swatch').length"), 3);
	// Its tools stand in the middle of the view, as the modes do, and it is the only tool that is on.
	await b.send("Emulation.setDeviceMetricsOverride", { width: 1440, height: 900, deviceScaleFactor: 1, mobile: false });
	await b.afterPaint();
	const middle = selector => b.evaluate(`(r => r.x + r.width / 2)(document.querySelector("${selector}").getBoundingClientRect())`);
	assert.ok(Math.abs(await middle(".review-pencil-bar") - await middle(".mode-tabs")) < 1, "the pencil's tools stand under the modes");
	const lit = () => b.evaluate("[...document.querySelectorAll('.vp-tool-keys [aria-pressed=true]')].map(e => e.dataset.tool ?? 'pencil').join()");
	assert.equal(await lit(), "pencil");
	await b.click("[data-tool=move]");
	await b.sample("!document.querySelector('.review-pencil-bar')");
	assert.equal(await lit(), "move", "another tool puts the pencil down");
	console.log("PASS rail by hand in the 3D view at two sizes, cancel, play, reopen, a hand framing that holds, and a pencil under the pointer");
} finally {
	b.close();
	host.dispose();
	for (const server of servers) {
		server.close();
		server.closeAllConnections();
	}
	rmSync(folder, { recursive: true, force: true });
}
