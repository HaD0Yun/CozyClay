#!/usr/bin/env node
// Mesh props end to end: the unit-cube GLB, then OBJ, then FBX fixture goes
// through the set's real file input. Each must land in the hierarchy, stand
// 1 m tall, draw the file's own mesh rather than the grey placeholder, take
// clay on request, and survive a page reload.
//
// Run: `npm run dev:ui -- --port 5180` in one shell, then
//   QA_URL=http://127.0.0.1:5180/app/ CDP_PORT=9222 node tools/qa-browser.mjs -- \
//     node test/verify-mesh-browser.mjs

import { fileURLToPath } from "node:url";

const fixture = (name) => fileURLToPath(new URL(`./fixtures/${name}`, import.meta.url));
const port = Number(process.env.CDP_PORT || 9222);
const targets = await (await fetch(`http://127.0.0.1:${port}/json`)).json();
const target = targets.find((entry) => entry.type === "page" && entry.webSocketDebuggerUrl);
if (!target) throw new Error(`no page target with a debugger URL on CDP port ${port}`);

const socket = new WebSocket(target.webSocketDebuggerUrl);
await new Promise((resolve, reject) => {
	socket.onopen = resolve;
	socket.onerror = reject;
});

let lastId = 0;
const waiting = new Map();
const pageErrors = [];
socket.onmessage = (event) => {
	const message = JSON.parse(event.data);
	if (message.method === "Runtime.exceptionThrown") {
		const details = message.params.exceptionDetails;
		pageErrors.push(details.exception?.description ?? details.text);
		return;
	}
	const entry = waiting.get(message.id);
	if (!entry) return;
	waiting.delete(message.id);
	if (message.error) entry.reject(new Error(JSON.stringify(message.error)));
	else entry.resolve(message.result);
};
const call = (method, params = {}) => new Promise((resolve, reject) => {
	const id = ++lastId;
	waiting.set(id, { resolve, reject });
	socket.send(JSON.stringify({ id, method, params }));
});
const evaluate = async (expression) => {
	const reply = await call("Runtime.evaluate", { expression, returnByValue: true, awaitPromise: true });
	if (reply.exceptionDetails) throw new Error(reply.exceptionDetails.exception?.description || "evaluate failed");
	return reply.result.value;
};
const pause = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
const until = async (expression, timeoutMs) => {
	const deadline = Date.now() + timeoutMs;
	while (Date.now() < deadline) {
		if (await evaluate(expression).catch(() => false)) return true;
		await pause(120);
	}
	return false;
};

let failed = 0;
const check = (name, ok, detail = "") => {
	console.log(ok ? `PASS ${name}` : `FAIL ${name} — ${detail}`);
	if (!ok) failed += 1;
};

// Reads every material-bearing mesh in the stage and reports which of the
// three fixture meshes, and whether any clay, is on stage.
const PROBE = `(() => {
	let node = window.__cozyclay?.shotCam;
	while (node && !node.isScene) node = node.parent;
	const found = { glb: false, glbShadow: false, obj: false, fbx: false, clay: false, meshes: 0 };
	if (!node) return found;
	node.traverse((object) => {
		if (!object.isMesh || !object.material) return;
		const material = Array.isArray(object.material) ? object.material[0] : object.material;
		if (!material) return;
		found.meshes += 1;
		const clay = material.userData?.clayOwned === true;
		if (clay) found.clay = true;
		const colour = material.color;
		const grey = colour?.getHexString?.() === "c2c6c8";
		if (material.name === "Cube" || (colour && Math.abs(colour.r - 0.8) <= 0.08 && colour.g < 0.4)) {
			found.glb = true;
			if (object.castShadow) found.glbShadow = true;
		}
		if (!clay && !grey && colour && colour.r > 0.9 && colour.g > 0.9) found.obj = true;
		// The FBX criterion includes casting a shadow, so one flag covers both claims.
		if (!clay && !grey && object.castShadow && object.name === "Cube" && material.type === "MeshPhongMaterial") found.fbx = true;
	});
	return found;
})()`;
const probe = () => evaluate(PROBE).catch((error) => ({ error: error.message }));

const READY = "!!window.__sceneHistory && document.querySelectorAll('.hierarchy-row').length > 0";
const ROWS = "[...document.querySelectorAll('.hierarchy-row')].filter((row) => row.textContent.includes('unit-cube')).length";
const rowsAtLeast = (count) => `${ROWS} >= ${count}`;
const rowTexts = () => evaluate("[...document.querySelectorAll('.hierarchy-row')].map((row) => row.textContent.trim())").catch(() => []);
const IMPORT_INPUT = (extension) => `[...document.querySelectorAll('input[type=file]')].find((input) => (input.getAttribute('accept') || '').includes('${extension}'))`;

const clickProps = () => evaluate(`(() => {
	const row = [...document.querySelectorAll('.hierarchy-row')].find((entry) => /Props|소품/.test(entry.textContent));
	row?.click();
	return !!row;
})()`);
// After a reload the Props group may come back folded; selecting the row does not unfold it.
const UNFOLD_PROPS = `(() => {
	const wrap = document.querySelector('.hierarchy-row-wrap[data-node-id="props"]');
	if (wrap?.getAttribute('aria-expanded') === 'false') wrap.querySelector('.hierarchy-toggle')?.click();
	return true;
})()`;
const unfoldProps = () => evaluate(UNFOLD_PROPS);

const reload = async () => {
	await pause(600);
	await call("Page.reload");
	await until("!!document.querySelector('canvas')", 30000);
	await until(READY, 12000);
};

const pickFile = async (extension, file) => {
	await clickProps();
	if (!(await until(`!!${IMPORT_INPUT(extension)}`, 8000))) return false;
	const { result } = await call("Runtime.evaluate", { expression: IMPORT_INPUT(extension) });
	if (!result?.objectId) return false;
	await call("DOM.setFileInputFiles", { objectId: result.objectId, files: [file] });
	return true;
};

const inspectorHeight = () => evaluate("Number(document.querySelector('.inspector-scroll [data-field=mesh-height]')?.value)").catch(() => NaN);
const clayChecked = () => evaluate("document.querySelector('.inspector-scroll [data-field=mesh-clay]')?.checked ?? null").catch(() => null);
const clickClay = () => evaluate("document.querySelector('.inspector-scroll [data-field=mesh-clay]')?.click()");
const near = (value, wanted) => Math.abs(value - wanted) <= 0.02;
const meshUntil = (key, timeoutMs) => until(`(${PROBE}).${key}`, timeoutMs);

const freshChecks = async (label) => {
	const height = await inspectorHeight();
	check(`a fresh ${label} stands 1 m tall`, near(height, 1), JSON.stringify({ height }));
	const clay = await clayChecked();
	check(`a fresh ${label} has clay off`, clay === false, JSON.stringify({ clay }));
};
const reloadDetail = async () => JSON.stringify({ rows: await rowTexts(), probe: await probe() });

try {
	await call("Page.enable");
	await call("Runtime.enable");
	await call("DOM.enable");
	await until(READY, 12000);

	// GLB
	await clickProps();
	check("the set offers a GLB import", await until(`!!${IMPORT_INPUT(".glb")}`, 8000));
	await pickFile(".glb", fixture("unit-cube.glb"));
	check("a picked GLB becomes an object in the set", await until(rowsAtLeast(1), 10000), await reloadDetail());
	const glbHeight = await inspectorHeight();
	check("a fresh model stands 1 m tall", near(glbHeight, 1), JSON.stringify({ height: glbHeight }));
	const glbClay = await clayChecked();
	check("clay is off until asked for", glbClay === false, JSON.stringify({ clay: glbClay }));
	check("the file mesh is on stage, not the grey placeholder", await meshUntil("glb", 12000), JSON.stringify(await probe()));
	check("the imported mesh casts a shadow", (await probe()).glbShadow === true, JSON.stringify(await probe()));
	await clickClay();
	check("turning clay on replaces the file material", await meshUntil("clay", 4000), JSON.stringify(await probe()));
	await evaluate(`(() => {
		const input = document.querySelector('.inspector-scroll [data-field=mesh-height]');
		Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value').set.call(input, '0.5');
		input.dispatchEvent(new Event('input', { bubbles: true }));
		input.dispatchEvent(new Event('change', { bubbles: true }));
	})()`);
	await pause(300);
	const halfHeight = await inspectorHeight();
	check("the inspector can set height to 0.5 m", near(halfHeight, 0.5), JSON.stringify({ height: halfHeight }));
	await evaluate("document.querySelector('[data-testid=content-tab-content]')?.click()");
	await until("!!document.querySelector('[data-testid=content-folder-props]')", 4000);
	await evaluate("document.querySelector('[data-testid=content-folder-props]')?.click()");
	check("the Content Props folder lists the imported model", await until(
		"[...document.querySelectorAll('[data-testid=content-asset] .content-tile-name')].some((tile) => tile.textContent.includes('unit-cube'))",
		8000,
	));
	await reload();
	await clickProps();
	check("the mesh object comes back after a reload", await until(
		`${rowsAtLeast(1)} || (${PROBE}).glb || (${PROBE}).clay`,
		15000,
	), await reloadDetail());

	// OBJ
	await unfoldProps();
	check("the set offers an OBJ import on the same control", await pickFile(".obj", fixture("unit-cube.obj")));
	check("a picked OBJ becomes a second object in the set", await until(rowsAtLeast(2), 10000), await reloadDetail());
	await freshChecks("OBJ");
	check("the OBJ file mesh is on stage, not the grey placeholder", await meshUntil("obj", 12000), JSON.stringify(await probe()));
	await clickClay();
	check("turning clay on an OBJ replaces the default material", await meshUntil("clay", 4000), JSON.stringify(await probe()));
	await reload();
	await unfoldProps();
	check("the OBJ object comes back after a reload next to the GLB", await until(rowsAtLeast(2), 15000), await reloadDetail());

	// FBX
	check("the set offers an FBX import on the same control", await pickFile(".fbx", fixture("unit-cube.fbx")));
	check("a picked FBX becomes a third object in the set", await until(`(${UNFOLD_PROPS}, ${rowsAtLeast(3)})`, 10000), await reloadDetail());
	await freshChecks("FBX");
	check("the FBX file mesh is on stage, not the grey placeholder", await meshUntil("fbx", 12000), JSON.stringify(await probe()));
	await clickClay();
	check("turning clay on an FBX replaces the file material", await until(`(() => { const found = ${PROBE}; return found.clay && !found.fbx; })()`, 4000), JSON.stringify(await probe()));
	await reload();
	await unfoldProps();
	check("the FBX object comes back after a reload next to the GLB and OBJ", await until(rowsAtLeast(3), 15000), await reloadDetail());

	check("no uncaught page errors", pageErrors.length === 0, pageErrors.join(" | "));
} finally {
	socket.close();
}

if (failed) process.exit(1);
console.log("all mesh browser checks PASS");
