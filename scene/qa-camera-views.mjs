// node tools/run-qa.mjs --scene scene/qa-camera-views.mjs
// Regression checks for rail position edits (CAM-3), keyed vs locked roll (CAM-4),
// real module bounds for Frame all / axis views (PM-1), Recenter on subject (PM-2),
// and uncut lens feedback (SO-9).
import assert from "node:assert/strict";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { openSceneHost } from "../bin/scene/host.mjs";
import { serveScene } from "../bin/scene/serve.mjs";
import { cameraBrowser } from "../test/camera-browser-harness.mjs";

const folder = mkdtempSync(join(tmpdir(), "qa-cam-views-")), host = openSceneHost();
const b = await cameraBrowser();
const servers = [];
const open = async (source) => {
	const file = join(folder, `s-${servers.length}`, "content.js");
	host.ensureScene(file);
	if (source) writeFileSync(file, source);
	const server = await serveScene({ port: 0, file, sceneId: `qa-cam-views/${servers.length}` });
	servers.push(server);
	await b.send("Emulation.setDeviceMetricsOverride", { width: 1440, height: 900, deviceScaleFactor: 1, mobile: false });
	await b.navigate(`http://127.0.0.1:${server.address().port}/scene/`);
	await b.waitFor("window.__cozyclay?.shotCam && document.querySelector('.hierarchy-row')");
	await b.afterPaint();
	return { file, port: server.address().port, tool: (name, args = {}) => host.openTools()({ file, port: server.address().port }, "scene_" + name, args) };
};
const typeField = async (index, text) => {
	const pos = await b.evaluate(`(() => { const i = document.querySelectorAll('[data-testid=camera-transform] input')[${index}]; const r = i.getBoundingClientRect(); return { x: r.left + r.width / 2, y: r.top + r.height / 2 }; })()`);
	await b.mouse("mouseMoved", pos);
	await b.mouse("mousePressed", { ...pos, button: "left", buttons: 1, clickCount: 1 });
	await b.mouse("mouseReleased", { ...pos, button: "left", buttons: 0, clickCount: 1 });
	await b.evaluate("document.activeElement?.select?.()");
	await b.send("Input.insertText", { text: String(text) });
	for (const type of ["keyDown", "keyUp"]) await b.send("Input.dispatchKeyEvent", { type, key: "Enter", code: "Enter", windowsVirtualKeyCode: 13 });
	await b.afterPaint(); await b.afterPaint();
};
const shotPose = () => b.evaluate("(() => { const c = window.__cozyclay.shotCam; return { x: +c.position.x.toFixed(3), y: +c.position.y.toFixed(3), z: +c.position.z.toFixed(3), roll: +(c.rotation.z * 180 / Math.PI).toFixed(2), fov: +c.fov.toFixed(2) }; })()");

try {
	// 1. CAM-3 + CAM-4: rail position edit moves the rail and keeps roll; roll is locked with reason on rail, editable on keyed cut.
	const railScene = `export default ({ THREE: T, scene, group, mesh }) => {
		const g = group({ id: "box", name: "Box" });
		mesh(g, new T.BoxGeometry(1, 1, 1), new T.MeshStandardMaterial({ color: 0xcc8844 }), 0, 0.5, 0);
		scene.add(new T.HemisphereLight(0xffffff, 0x444444, 2));
		return { cuts: [0, 120], frame() {}, shot(f, i, u) { return i === 0 ? [0, 1.5, 6 - 2 * u, 0, 0.8, 0, 40, 0.3] : [4, 2, 4, 0, 0.5, 0, 30, 0.2]; } };
	};`;
	const s1 = await open(railScene);
	await b.waitFor("document.querySelectorAll('.tl-shot-block').length === 2");
	await b.evaluate("window.__cozyclay.setFrame(30)");
	await b.click('[data-node-id="camera"] .hierarchy-row');
	await b.waitFor("document.querySelector('[data-testid=camera-transform] input')");
	await typeField(0, "0.80");
	await b.evaluate("window.__cozyclay.setFrame(50)"); await b.afterPaint();
	await b.evaluate("window.__cozyclay.setFrame(30)"); await b.afterPaint(); await b.afterPaint();
	const railPose = await shotPose();
	assert.ok(Math.abs(railPose.x - 0.8) < 0.02, `rail X persisted: ${railPose.x}`);
	assert.ok(Math.abs(railPose.roll - 17.19) < 0.5, `rail roll kept: ${railPose.roll}`);
	const railRoll = await b.evaluate("(() => { const i = document.querySelectorAll('[data-testid=camera-transform] input')[5]; return { disabled: i.disabled, title: i.closest('[title]')?.title ?? '' }; })()");
	assert.equal(railRoll.disabled, true, "rail roll stays locked");
	assert.ok(!/끌어 조절|drag/i.test(railRoll.title), `rail roll tooltip names the lock reason: ${railRoll.title}`);

	// Switch to keyed cut (frame 150): roll is editable and persists across scrub.
	await b.evaluate("window.__cozyclay.setFrame(150)"); await b.afterPaint(); await b.afterPaint();
	assert.equal(await b.evaluate("document.querySelectorAll('[data-testid=camera-transform] input')[5].disabled"), false, "keyed cut roll is editable");
	await typeField(5, "25");
	await b.evaluate("window.__cozyclay.setFrame(170)"); await b.afterPaint();
	await b.evaluate("window.__cozyclay.setFrame(150)"); await b.afterPaint(); await b.afterPaint();
	assert.ok(Math.abs((await shotPose()).roll - 25) < 0.3, "keyed roll edit persists across scrub");
	assert.equal((await s1.tool("status")).cuts[0].byHand, true, "rail shift marks cut byHand");

	// 2. PM-1 + PM-2: large module bounds frame outside the model; Recenter frames off-origin object and refuses empty scene.
	const bigScene = `export default ({ THREE: T, scene, group, mesh }) => {
		const g = group({ id: "ground", name: "Ground" });
		mesh(g, new T.BoxGeometry(18, 0.2, 18), new T.MeshStandardMaterial({ color: 0x445566 }), 0, -0.1, 0);
		const t = group({ id: "far", name: "FarTower" });
		mesh(t, new T.BoxGeometry(1, 2, 1), new T.MeshStandardMaterial({ color: 0xcc6633 }), 6, 1, -4);
		scene.add(new T.HemisphereLight(0xffffff, 0x444444, 2));
		return { cuts: [0], frame() {}, shot() { return [0, 2, 6, 0, 1, 0, 40, 0]; } };
	};`;
	await open(bigScene);
	await b.evaluate("window.__framed = new Promise(r => window.addEventListener('cozyclay:editor-framed', () => r(true), { once: true })); true");
	await b.click("[data-testid=view-camera-trigger]");
	await b.click("[data-testid=view-frame-all]");
	await b.evaluate("window.__framed");
	const distAll = await b.evaluate("window.__cozyclay.editorCam.position.length()");
	assert.ok(distAll > 15, `Frame all uses real 18m ground bounds (distance=${distAll.toFixed(1)})`);

	// Select FarTower and Recenter on subject -> shotCam frames FarTower near x=6, z=-4.
	const towerRow = await b.evaluate("(() => { const r = [...document.querySelectorAll('.hierarchy-row')].find(e => e.textContent.includes('FarTower')); const b = r.getBoundingClientRect(); return { x: b.left + b.width / 2, y: b.top + b.height / 2 }; })()");
	await b.mouse("mouseMoved", towerRow);
	await b.mouse("mousePressed", { ...towerRow, button: "left", buttons: 1, clickCount: 1 });
	await b.mouse("mouseReleased", { ...towerRow, button: "left", buttons: 0, clickCount: 1 });
	await b.afterPaint();
	await b.click("[data-testid=view-camera-trigger]");
	await b.click("button[aria-label='피사체 다시 맞추기'], button[aria-label='Recenter on subject']");
	await b.afterPaint(); await b.afterPaint();
	const towerShot = await shotPose();
	assert.ok(towerShot.x > 5 && towerShot.z < 1, `Recenter framed selected FarTower: ${JSON.stringify(towerShot)}`);

	// 3. SO-9: uncut lens pick tells the user adding a shot keeps it, and adding a shot keeps it.
	await open();
	await b.click('[data-node-id="camera"] .hierarchy-row');
	await b.waitFor("document.querySelector('[data-testid=lens-value]')");
	await b.click("[data-testid=lens-value]");
	await b.click("[data-lens='50']");
	await b.afterPaint();
	const pickToast = await b.evaluate("[...document.querySelectorAll('.toast,[role=status]')].map(e => e.innerText).join(' ')");
	assert.ok(/샷을 추가|add a shot/i.test(pickToast), `uncut lens pick explains adding a shot keeps it: ${pickToast}`);
	await b.evaluate("window.__cozyclay.setFrame(1)"); await b.afterPaint(); await b.afterPaint();
	const resetToast = await b.evaluate("[...document.querySelectorAll('.toast,[role=status]')].map(e => e.innerText).join(' ')");
	assert.ok(/돌아갔|returned|샷을 추가|add a shot/i.test(resetToast), `scrub reset does not happen silently: ${resetToast}`);

	// 4. LOOK-2: View > Top toggles the Top-View inset visible and hidden.
	const insetRect = () => b.evaluate("(() => { const r = document.querySelector('.vp-inset')?.getBoundingClientRect(); return r ? { w: Math.round(r.width), h: Math.round(r.height) } : null; })()");
	assert.equal((await insetRect()).w, 0, "Top-View starts hidden");
	await b.click("[data-testid=view-camera-trigger]");
	await b.evaluate("([...document.querySelectorAll('[role=menu] [role=menuitemcheckbox]')].find(e => /탑|Top/.test(e.innerText))).click()");
	await b.afterPaint(); await b.afterPaint();
	assert.ok((await insetRect()).w > 150, `View > Top opens inset: ${JSON.stringify(await insetRect())}`);
	await b.evaluate("([...document.querySelectorAll('[role=menu] [role=menuitemcheckbox]')].find(e => /탑|Top/.test(e.innerText))).click()");
	await b.afterPaint(); await b.afterPaint();
	assert.equal((await insetRect()).w, 0, "second press hides Top-View inset");

	// 5. LOOK-3 + LOOK-4: Shot preset & Cam preset on uncut scene create a shot, change capture, and undo in one step.
	const pickSelect = (aria, val) => b.evaluate(`(() => { const e = document.querySelector('[role=menu] select[aria-label="${aria}"]'); Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, 'value').set.call(e, ${JSON.stringify(val)}); e.dispatchEvent(new Event('change', { bubbles: true })); return e.value; })()`);
	const uncut = await open();
	const capBefore = (await uncut.tool("capture", { frame: 0 })).image;
	await b.click("[data-testid=view-camera-trigger]");
	await pickSelect("Shot preset", "closeup");
	await b.afterPaint(); await b.afterPaint();
	assert.equal((await uncut.tool("status")).cuts.length, 1, "Shot preset on uncut frame creates a shot");
	const capClose = (await uncut.tool("capture", { frame: 0 })).image;
	assert.notEqual(capClose, capBefore, "Shot preset updates scene_capture");
	await pickSelect("Camera preset", "mocapLocomotion");
	await b.afterPaint(); await b.afterPaint();
	assert.equal(await b.evaluate("document.querySelector('[role=menu] select[aria-label=\"Camera preset\"]')?.value"), "mocapLocomotion", "Cam preset keeps its selection");
	const capMocap = (await uncut.tool("capture", { frame: 0 })).image;
	assert.notEqual(capMocap, capClose, "Cam preset frames the shot and updates scene_capture");
	await uncut.tool("control", { steps: [{ action: "undo", args: {} }] });
	await b.afterPaint(); await b.afterPaint();
	const capUndo = (await uncut.tool("capture", { frame: 0 })).image;
	assert.equal(capUndo, capClose, "one undo restores the framing before the Cam preset");

	// 6. A rail an agent draws in a scene without people is ridden, looking at what the shot had in its middle; its speed
	// is one field: twice as fast arrives in half the time and stays there, and two fingers up over it are one undo step.
	const ride = await open();
	const shotId = (await ride.tool("control", { steps: [{ action: "shot.create", args: {} }] })).cuts[0].id;
	await ride.tool("control", { steps: [{ action: "shot.setCameraRail", args: { shotId, points: [{ x: -1.9, z: -0.6 }, { x: -1.7, z: 0.8 }, { x: -1, z: 2 }] } }] });
	const ridden = async frame => { await b.evaluate(`window.__cozyclay.setFrame(${frame})`); await b.afterPaint(); await b.afterPaint(); const { x, z } = await shotPose(); return [x, z]; };
	assert.deepEqual([await ridden(0), await ridden(39)], [[-1.9, -0.6], [-1, 2]], "the camera rides the rail from end to end");
	const field = "[data-testid=camera-rail-speed]", speed = () => b.evaluate(`Number(document.querySelector("${field}").value)`);
	await b.click('[data-node-id="camera"] .hierarchy-row');
	await b.waitFor(`document.querySelector("${field}")`);
	const pace = await speed();
	await b.click(field);
	await b.evaluate("document.activeElement.select()");
	await b.send("Input.insertText", { text: String(pace * 2) });
	for (const type of ["keyDown", "keyUp"]) await b.send("Input.dispatchKeyEvent", { type, key: "Enter", code: "Enter", windowsVirtualKeyCode: 13 });
	assert.notDeepEqual(await ridden(10), [-1, 2], "still under way");
	assert.deepEqual([await ridden(21), await ridden(39)], [[-1, 2], [-1, 2]], "twice as fast: there at half time, and it stays");
	assert.equal(await b.evaluate(`document.querySelectorAll("${field}").length`), 1, "one speed field");
	const fast = await speed(), spot = await b.evaluate(`(() => { const r = document.querySelector("${field}").getBoundingClientRect(); return { x: r.x + r.width / 2, y: r.y + r.height / 2 }; })()`);
	await b.mouse("mouseWheel", { ...spot, deltaX: 0, deltaY: 40 });
	await b.afterPaint(); await b.afterPaint();
	assert.ok(await speed() > fast, "two fingers up make it faster");
	await ride.tool("control", { steps: [{ action: "undo", args: {} }] });
	await b.afterPaint(); await b.afterPaint();
	assert.equal(await speed(), fast);

	// A preset frames the thing that is picked, not the middle of the scene.
	const picked = (await ride.tool("control", { steps: [{ action: "object.add", args: { kind: "sphere", placement: { x: 6, y: 2, z: -4 } } }] })).objects.at(-1);
	assert.deepEqual(picked.position, [6, 2, -4], "it stands where it was put, height included");
	await b.waitFor(`document.querySelector('.inspector-sidebar').dataset.inspector === 'object:${picked.id}'`);
	// Many times over, one right after the other: a preset still on its way to the stage may not overrule the next.
	for (let round = 0; round < 12; round++) {
		for (const preset of ["wide", "closeup"]) await ride.tool("control", { steps: [{ action: "shot.frame", args: { preset } }] });
		await b.afterPaint(); await b.afterPaint();
		const near = await shotPose();
		assert.ok(Math.abs(Math.hypot(near.x - 6, near.y - 2.5, near.z + 4) - 1.3) < 0.05, `a close-up of the sphere, round ${round}: ${JSON.stringify(near)}`);
	}

	// 7. The shot card keeps its picture while the film plays: nothing moves here, so it is the picture of the still.
	// The shot is long, so that a slow picture is still taken inside it.
	const still = await open();
	await still.tool("control", { steps: [{ action: "shot.create", args: { range: { startFrame: 10, endFrameExclusive: 230 } } }, { action: "playhead", args: { frame: 19 } }] });
	await b.afterPaint(); await b.afterPaint();
	const card = await b.evaluate("(() => { const r = document.querySelector('.dock-shot-frame').getBoundingClientRect(); return { x: r.x, y: r.y + 24, width: r.width, height: r.height - 24, scale: 1 }; })()"); // below the shot's name: the browser smooths its letters in two ways
	const cardPicture = async () => (await b.send("Page.captureScreenshot", { format: "png", clip: card })).data;
	const paused = await cardPicture();
	await b.evaluate("[...document.querySelectorAll('.tl-transport button')].find(e => /재생|Play/.test(e.ariaLabel || e.title)).dataset.qa = 'play'");
	await b.click("[data-qa=play]");
	await b.waitFor("window.__cozyclay.tlFrame > 25");
	const playing = await cardPicture();
	const frame = await b.evaluate("window.__cozyclay.tlFrame");
	await b.waitFor(`window.__cozyclay.tlFrame > ${frame}`);
	// The browser may draw the picture one shade off; a missing or another picture is far more than that.
	const apart = await b.evaluate(`(async () => {
		const [one, other] = await Promise.all(${JSON.stringify([paused, playing])}.map(async (data) => {
			const image = await createImageBitmap(await (await fetch("data:image/png;base64," + data)).blob());
			const pen = new OffscreenCanvas(image.width, image.height).getContext("2d");
			pen.drawImage(image, 0, 0);
			return pen.getImageData(0, 0, image.width, image.height).data;
		}));
		return one.length === other.length ? one.reduce((most, value, i) => Math.max(most, Math.abs(value - other[i])), 0) : 255;
	})()`);
	assert.ok(apart <= 4, "the shot card shows the shot while it plays: " + apart + " of 255 apart");

	console.log("PASS rail position edit, keyed/locked roll, module Frame all bounds, Recenter, uncut lens notice, Top inset, Shot/Cam presets with undo, an agent's rail and its speed, and the shot card in playback");
} finally {
	b.close();
	host.dispose();
	for (const server of servers) { server.close(); server.closeAllConnections(); }
	rmSync(folder, { recursive: true, force: true });
}
