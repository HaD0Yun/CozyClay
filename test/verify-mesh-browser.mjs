#!/usr/bin/env node
// Mesh props end to end: the unit-cube GLB, then OBJ, then FBX fixture goes
// through the set's real file input. Each must land in the hierarchy, stand
// 1 m tall, draw the file's own mesh rather than the grey placeholder, take
// clay on request, and survive a page reload.
//
// Run: `npm run dev:ui -- --port 5180` in one shell, then
//   QA_URL=http://127.0.0.1:5180/app/ CDP_PORT=9222 node tools/qa-browser.mjs -- \
//     node test/verify-mesh-browser.mjs

import { assetCapture } from "./kernel/asset-capture.mjs";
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

// Match draw items to their owning document record. A placeholder and a
// click target can both be meshes, but neither is the imported Cube.
const PROBE = `(() => {
	const v = window.__cozyclayKernelView;
	const meshes = v.state().doc.scene.objects.filter(o => o.renderer === "mesh");
	const items = v.draw().items;
	return meshes.map(o => {
		const cube = items.find(i => i.owner?.sceneObjectId === o.id && i.name === "Cube" && i.geometry?.type === "BufferGeometry");
		return {
			id: o.assetId, height: o.height, clay: o.clay, material: cube?.materials[0]?.type,
			shadow: cube?.castShadow, vertices: cube?.geometry.vertices, indices: cube?.geometry.indices,
		};
	});
})()`;
const probe = () => evaluate(PROBE).catch(error => ({ error: error.message }));

const READY = "!window.__qaLeaving && !!window.__cozyclayKernelView?.state()?.doc?.scene && document.querySelectorAll('.hierarchy-row').length > 0";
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
	await evaluate("window.__qaLeaving = true");
	await call("Page.reload");
	if (!await until(READY, 30000)) throw new Error("Studio did not reload");
	await unfoldProps();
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
const cubesLoaded = count => `(() => {
	const meshes = ${PROBE};
	return meshes.length === ${count} && meshes.every(m => m.id && m.shadow && (m.indices || m.vertices) === 36);
})()`;
const capture = async () => (await evaluate(assetCapture("mesh"))).center;
const clayColour = ([r, g, b]) => r > g + 12 && g > b + 12 && b > 15;

const heightField = "document.querySelector('.inspector-scroll [data-field=mesh-height]')";
async function previewHeight(height) {
	await evaluate(`(() => {
		const input = ${heightField};
		input.focus();
		Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value').set.call(input, '${height}');
		input.dispatchEvent(new Event('input', { bubbles: true }));
	})()`);
	return until(`(${PROBE})[0].height === ${height}`, 4000);
}
const key = name => evaluate(`${heightField}.dispatchEvent(new KeyboardEvent("keydown", { key: "${name}", bubbles: true }))`);
const history = "() => [window.__sceneHistory().past, window.__cozyclayKernelView.state().history.past]";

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

	for (const [i, ext] of ["glb", "obj", "fbx"].entries()) {
		const label = ext.toUpperCase();
		const count = i + 1;
		await unfoldProps();
		check(`the set offers a ${label} import`, await pickFile("." + ext, fixture("unit-cube." + ext)));
		check(`the ${label} appears in the hierarchy`, await until(rowsAtLeast(count), 10000), await reloadDetail());
		await freshChecks(label);
		check(`the ${label} draws its file mesh with shadows`, await until(cubesLoaded(count), 12000), await reloadDetail());
		const mesh = (await probe()).at(-1);
		check(`the ${label} has its own material`, !mesh.clay && mesh.material === (i ? "MeshPhongMaterial" : "MeshStandardMaterial"), JSON.stringify(mesh));
		const colour = await capture();
		const [r, g, b] = colour;
		check(`the ${label} file colour is lit`, i ? r > 40 && Math.max(...colour) - Math.min(...colour) < 8 : r > g * 1.5 && g > b && b > 20, colour);
		await clickClay();
		check(`clay replaces this ${label}'s material`, await until(`(() => {
			const mesh = (${PROBE}).at(-1);
			return mesh.clay && mesh.material === "MeshStandardMaterial";
		})()`, 4000), await reloadDetail());
		const clay = await capture();
		check(`the ${label} clay is lit and differs from the file`, clayColour(clay) && clay.some((v, j) => Math.abs(v - colour[j]) > 10), JSON.stringify({ colour, clay }));
		if (!i) {
			const start = await evaluate(`(${history})()`);
			const steps = amount => `(${history})().every((n,i) => n === ${JSON.stringify(start)}[i] + ${amount})`;
			check("height changes before the edit is committed", await previewHeight(0.7), await reloadDetail());
			check("a preview adds no undo step", await evaluate(steps(0)));
			await key("Escape");
			check("Escape restores the mesh without an undo step", await until(`(${PROBE})[0].height === 1 && ${steps(0)}`, 4000), await reloadDetail());
			check("the inspector can preview a new height", await previewHeight(0.8), await reloadDetail());
			check("the inspector can set height to 0.5 m", await previewHeight(0.5), await reloadDetail());
			await key("Enter");
			check("Enter commits both previews as one undo step", await until(steps(1), 4000), JSON.stringify(await evaluate(`(${history})()`)));
			await evaluate("document.querySelector('[data-testid=dock-tab-assets]')?.click()");
			await until("!!document.querySelector('[data-testid=content-tab-content]')", 4000);
			await evaluate("document.querySelector('[data-testid=content-tab-content]')?.click()");
			check("the content browser lists the imported model", await until(
				`[...document.querySelectorAll('[data-testid=content-asset][data-asset-key^="mesh:"] .content-tile-name')].some(tile => tile.textContent.includes('unit-cube'))`,
				8000,
			));
		}
		const before = await probe();
		await reload();
		check(`the ${label} survives a reload with all earlier meshes`, await until(`(${UNFOLD_PROPS}, ${rowsAtLeast(count)} && ${cubesLoaded(count)})`, 15000), await reloadDetail());
		const after = await probe();
		check(`the ${label} keeps its size, clay and asset id`, JSON.stringify(before) === JSON.stringify(after), JSON.stringify({ before, after }));
		check(`the ${label} clay is still visible after reload`, clayColour(await capture()));
	}
	check("no uncaught page errors", pageErrors.length === 0, pageErrors.join(" | "));
} finally {
	socket.close();
}

if (failed) process.exit(1);
console.log("all mesh browser checks PASS");
