// node tools/run-qa.mjs --scene scene/qa-figure-pose.mjs
// A person the module builds: its lane is folded in the timeline, opens to handles on the joints, keys what is dragged,
// keeps the keys when the module is saved again, and the camera follows an object picked in Details.
import assert from "node:assert/strict";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { openSceneHost } from "../bin/scene/host.mjs";
import { serveScene } from "../bin/scene/serve.mjs";
import { cameraBrowser, savedScene } from "../test/camera-browser-harness.mjs";

const module = `export default ({ THREE: T, scene, group, mesh, person }) => {
	scene.add(new T.HemisphereLight(0xffffff, 0x444444, 2));
	const paint = new T.MeshStandardMaterial({ color: 0x3366aa }), box = new T.BoxGeometry();
	const man = person({ id: "man", name: "Man" });
	for (const node of Object.values(man)) if (node !== man.root) mesh(node, box, paint, 0, -0.1, 0, 0.1, 0.2, 0.1);
	const car = group({ id: "car", name: "Car" }, scene, -4, 0, -3);
	mesh(car, box, paint, 0, 0.5, 0, 3, 1, 1.5);
	const camera = new T.PerspectiveCamera(40, 16 / 9); camera.position.set(0, 1.4, 6);
	return { scene, camera, frames: 96, cuts: [{ name: "One", start: 0 }], frame(f) { man.leftUpperArm.rotation.x = f / 200; car.position.x = -4 + f * 0.1; } };
};`;
const folder = mkdtempSync(join(tmpdir(), "qa-figure-")), file = join(folder, "content.js"), host = openSceneHost();
const b = await cameraBrowser();
host.ensureScene(file);
writeFileSync(file, module);
const server = await serveScene({ port: 0, file, sceneId: "qa-figure" }), port = server.address().port;
const tool = (name, args = {}) => host.openTools()({ file, port }, "scene_" + name, args);
const lane = "[data-testid=scene-body-toggle]", keys = `(${savedScene}.objects.find(object => object.name === "Man")?.poseKeys?.body ?? [])`;
const hand = () => b.evaluate(`(() => {
	const { editorCam, ikChains } = window.__cozyclay, joint = ikChains.get("leftHand").bones[2];
	joint.updateWorldMatrix(true, false);
	const at = joint.getWorldPosition(joint.position.clone()), p = at.clone().project(editorCam), rect = document.querySelector(".vp-main").getBoundingClientRect();
	return { world: at.toArray(), x: rect.x + (1 + p.x) * rect.width / 2, y: rect.y + (1 - p.y) * rect.height / 2 };
})()`);
const apart = (a, b) => Math.hypot(...a.world.map((value, index) => value - b.world[index]));
const go = async frame => { await b.evaluate(`window.__cozyclay.setFrame(${frame})`); await b.afterPaint(); await b.afterPaint(); };
const shotX = async frame => { await go(frame); return b.evaluate("window.__cozyclay.shotCam.position.x"); };
try {
	await b.send("Emulation.setDeviceMetricsOverride", { width: 1440, height: 960, deviceScaleFactor: 1, mobile: false });
	await b.navigate(`http://127.0.0.1:${port}/scene/`);
	await b.waitFor(`window.__cozyclay?.shotCam && document.querySelector(${JSON.stringify(lane)})`);
	assert.equal(await b.evaluate(`document.querySelector(${JSON.stringify(lane)}).getAttribute("aria-expanded")`), "false", "the lane starts folded");
	assert.deepEqual((await tool("status")).objects.find(object => object.name === "Man").joints.includes("leftHand"), true, "the agent is told which joints can be posed");

	const motion = "[data-testid=scene-body-motion]";
	assert.equal(await b.sample(`document.querySelector('${motion} small')?.textContent`), "0–95 · 4.0s", "what the module moves is a box on the body's row");
	const middle = await b.evaluate("(r => r.x + r.width / 2)(document.querySelector('.mode-tabs').getBoundingClientRect())");
	const view = await b.evaluate("document.querySelector('.studio-right-column').getBoundingClientRect().x / 2");
	assert.ok(Math.abs(middle - view) < 2, "the modes stand in the middle over the view");

	const eye = () => b.evaluate("(c => [...c.position.toArray(), ...c.quaternion.toArray(), c.fov].join())(window.__cozyclay.editorCam)"), stageEye = await eye();
	await b.click(lane);
	await b.waitFor("document.querySelector('.app[data-workflow-mode=pose]') && window.__cozyclay.ikChains?.has('leftHand')");
	const rows = await b.evaluate("[...new Set([...document.querySelectorAll('.tl-head button')].map(e => { const r = e.getBoundingClientRect(); return Math.round(r.y + r.height / 2); }))].length");
	assert.equal(rows, 1, "play and the pose tools share one row");
	await b.afterPaint();
	assert.equal(await eye(), stageEye, "posing goes on in the view of the stage");
	await go(40);
	const before = await hand(), code = {};
	for (const frame of [30, 60]) { await go(frame); code[frame] = await hand(); }
	await go(40);
	await b.drag(before, 60, -90);
	assert.deepEqual((await b.sample(keys, "value.length === 3", 6000)).map(row => row.frame), [34, 40, 46], "a drag is a pose that comes in and goes out over six frames");
	const after = await hand();
	assert.ok(apart(before, after) > 0.1, "the hand went with the pointer");
	// Delete takes the pose key at the playhead, never the body it belongs to.
	await b.evaluate("document.activeElement?.blur()");
	for (const type of ["keyDown", "keyUp"]) await b.send("Input.dispatchKeyEvent", { type, key: "Delete", code: "Delete", windowsVirtualKeyCode: 46 });
	await b.sample(keys, "!value.some(row => row.frame === 40)", 6000);
	assert.equal(await b.evaluate(`${savedScene}.objects.some(object => object.name === "Man")`), true, "the body stays");
	await b.key("z", 2);
	await b.sample(keys, "value.length === 3", 6000);
	for (const frame of [30, 60]) { await go(frame); assert.ok(apart(code[frame], await hand()) < 1e-6, "farther off the module's own movement plays, frame " + frame); }
	// Pulling the hollow dot away makes the blend longer.
	const dot = await b.evaluate(`(() => { const r = document.querySelector('.tl-part-key[data-frame="46"]').getBoundingClientRect(), row = document.querySelector('.tl-part-row').getBoundingClientRect(); return { x: r.x + r.width / 2, y: r.y + r.height / 2, frame: row.width / 95 }; })()`);
	await b.drag(dot, dot.frame * 24, 0);
	assert.deepEqual((await b.sample(keys, "value.at(-1).frame > 60", 6000)).map(row => row.frame), [34, 40, 70]);
	const moving = {};
	for (const frame of [36, 40, 60, 80]) { await go(frame); moving[frame] = await hand(); }
	assert.ok(apart(code[60], moving[60]) > 0.02);
	// Merged, the body moves the same and the keys are gone; Undo brings them back.
	await b.click("[data-testid=pose-merge-leftArm]");
	await b.sample(keys, "value.length === 0", 6000);
	for (const frame of [36, 40, 60, 80]) { await go(frame); assert.ok(apart(moving[frame], await hand()) < 1e-4, "merged, frame " + frame); }
	assert.deepEqual((await tool("status")).objects.find(object => object.name === "Man").posedMotion, [34, 70], "the agent sees what was merged");
	await b.key("z", 2);
	await b.sample(keys, "value.length === 3", 6000);

	await b.click(lane);
	await b.waitFor("document.querySelector('.app[data-workflow-mode=scene]')");
	assert.equal(await b.evaluate("document.querySelectorAll('.tl-track.ik .tl-marker').length"), 1, "folded, the lane still shows the key");
	const { revision } = await tool("read");
	const saved = await tool("edit", { revision, edits: [["0x3366aa", "0xaa6633"]] });
	assert.ok(!saved.error && !saved.rejected, "the module is saved again");
	assert.deepEqual((await tool("status")).objects.find(object => object.name === "Man").poseKeys, [40], "the user's key is still there, and the agent sees it");

	await b.click("[data-node-id=camera] .hierarchy-row");
	await b.waitFor("document.querySelector('[data-testid=camera-follow-target]')");
	const still = await shotX(80) - await shotX(20);
	assert.ok(Math.abs(still) < 1e-6);
	await b.evaluate(`(() => {
		const select = document.querySelector("[data-testid=camera-follow-target]");
		select.value = [...select.options].find(option => option.textContent === "Car").value;
		select.dispatchEvent(new Event("change", { bubbles: true }));
	})()`);
	await b.sample(savedScene + ".shotDocument.shots[0]", "value.camera.mode === 'follow' && value.subjectIds?.length === 1", 6000);
	assert.ok(Math.abs(await shotX(80) - await shotX(20) - 6) < 0.3, "the camera goes along with the car");
	// The shot's camera goes along while a body is posed too.
	await b.click(lane);
	await b.waitFor("document.querySelector('.app[data-workflow-mode=pose]')");
	assert.ok(Math.abs(await shotX(80) - await shotX(20) - 6) < 0.3, "and while posing");
	console.log("PASS a module's person is posed by its joints, keeps its keys, and a camera follows the picked object");
} finally {
	b.close();
	server.close();
	server.closeAllConnections();
	host.dispose();
	rmSync(folder, { recursive: true, force: true });
}
