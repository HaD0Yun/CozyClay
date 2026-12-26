// node tools/run-qa.mjs --scene scene/qa-show-tools.mjs
// Show menu and Hide on a scene whose meshes and lights come from its own code: each switch has to change the picture.
import assert from "node:assert/strict";
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { openSceneHost } from "../bin/scene/host.mjs";
import { serveScene } from "../bin/scene/serve.mjs";
import { cameraBrowser, savedScene } from "../test/camera-browser-harness.mjs";

const folder = mkdtempSync(join(tmpdir(), "qa-show-")), host = openSceneHost(), file = join(folder, "content.js");
host.ensureScene(file);
const server = await serveScene({ port: 0, file });
const b = await cameraBrowser();
const objects = `${savedScene}?.objects`;
// The cube fills the middle of the part of the stage no panel covers; its pixel is read from the drawn canvas.
let middle;
const pixel = async () => {
	await b.afterPaint();
	return b.evaluate(`(() => {
		const stage = document.querySelector(".viewport canvas"), scale = stage.width / stage.clientWidth;
		const copy = Object.assign(document.createElement("canvas"), { width: 1, height: 1 }).getContext("2d");
		copy.drawImage(stage, ${middle.x} * scale, ${middle.y} * scale, 1, 1, 0, 0, 1, 1);
		return [...copy.getImageData(0, 0, 1, 1).data].slice(0, 3);
	})()`);
};
const differs = (a, c) => Math.max(...a.map((value, i) => Math.abs(value - c[i]))) > 12;
const show = async (item) => {
	await b.click("[data-testid=view-menu-trigger]");
	await b.waitFor(`document.querySelector('${item}')`);
	await b.click(item);
	await b.escape();
	await b.afterPaint();
};
const press = async ({ x, y }) => {
	for (const [type, buttons] of [["mousePressed", 1], ["mouseReleased", 0]]) await b.mouse(type, { x, y, button: "left", buttons, clickCount: 1 });
	await b.afterPaint();
};
try {
	await b.send("Emulation.setDeviceMetricsOverride", { width: 1440, height: 900, deviceScaleFactor: 1, mobile: false });
	await b.navigate(`http://127.0.0.1:${server.address().port}/scene/`);
	await b.waitFor("window.__cozyclay?.shotCam && document.querySelector('[data-testid=view-menu-trigger]')");
	middle = await b.evaluate(`(() => {
		const box = s => document.querySelector(s).getBoundingClientRect();
		return { x: Math.round(box(".studio-right-column").left / 2), y: Math.round((box(".viewport-titlebar").bottom + box(".studio-dock-slot").top) / 2) };
	})()`);
	const plain = await pixel();

	for (const item of ["[data-testid=view-xray]", ".auto-color-toggle"]) {
		await show(item);
		assert.ok(differs(await pixel(), plain), item + " changes the scene's own meshes");
		await show(item);
		assert.ok(!differs(await pixel(), plain), item + " gives the materials back");
	}

	// Two clicks measure and select nothing; Escape puts the ruler away.
	const selected = "document.querySelector('[data-node-id][aria-selected=true]')?.dataset.nodeId ?? null";
	const before = await b.evaluate(selected);
	await show("[data-testid=measure-tool]");
	await press({ x: middle.x - 40, y: middle.y });
	await press({ x: middle.x + 40, y: middle.y });
	assert.ok(differs(await pixel(), plain), "the ruler draws its line between the two points");
	assert.equal(await b.evaluate(selected), before, "a measuring click selects nothing");
	await b.escape();
	assert.ok(!differs(await pixel(), plain), "Escape puts the ruler away");

	// New words stand beside what is there, and a hidden object is not drawn.
	await b.click("[data-testid=viewport-add]");
	const words = `[...document.querySelectorAll('.add-object-item')].find((item) => /^(Text|텍스트|文本|文字)/.test(item.textContent.trim()))`;
	await b.waitFor(words);
	await b.evaluate(`${words}.click()`);
	const rows = await b.sample(objects, "value?.some(row => row.renderer === 'text')");
	assert.ok(rows.find((row) => row.renderer === "text").x >= 1, "new text is not born inside the cube");
	const cube = "[data-node-id='object:" + rows.find((row) => row.renderer === "empty").id + "'] .hierarchy-row";
	const at = await b.centre(cube);
	for (const [type, buttons] of [["mousePressed", 2], ["mouseReleased", 0]]) await b.mouse(type, { ...at, button: "right", buttons, clickCount: 1 });
	await b.waitFor("document.querySelector('.hierarchy-context-item')");
	await b.click(".hierarchy-context-item");
	await b.sample(objects, "value.some(row => row.hidden)");
	assert.ok(differs(await pixel(), plain), "a hidden object is not drawn");
	console.log("PASS X-Ray, Auto Color, ruler, new text and Hide on a scene made in code");
} finally {
	b.close();
	host.dispose();
	server.close();
	server.closeAllConnections();
	rmSync(folder, { recursive: true, force: true });
}
