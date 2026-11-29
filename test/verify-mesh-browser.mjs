#!/usr/bin/env node
// End-to-end GLB mesh props in a real browser. The Node suites already cover
// the magic bytes, the fit rule and the scene record; this one feeds the
// unit-cube fixture to the real file input and checks that the model lands in
// the hierarchy, stands 1 m tall, draws the file's mesh (not the grey
// placeholder), survives clay and comes back after a reload. OBJ and FBX
// follow through the same control.
//
// Run:
//   npm run dev:ui -- --port 5191
//   QA_URL=http://127.0.0.1:5191/app/ CDP_PORT=9322 npm run qa:browser -- node test/verify-mesh-browser.mjs
import { fileURLToPath } from "node:url";

const fixture = (name) => fileURLToPath(new URL(`./fixtures/${name}`, import.meta.url));
const GLB_PATH = fixture("unit-cube.glb");
const OBJ_PATH = fixture("unit-cube.obj");
const FBX_PATH = fixture("unit-cube.fbx");

const cdpPort = Number(process.env.CDP_PORT || 9222);
const targets = await (await fetch(`http://127.0.0.1:${cdpPort}/json`)).json();
const target = targets.find((entry) => entry.type === "page" && entry.webSocketDebuggerUrl);
if (!target) throw new Error(`No page target on the QA browser at port ${cdpPort}.`);
const ws = new WebSocket(target.webSocketDebuggerUrl);
await new Promise((resolve, reject) => {
	ws.addEventListener("open", resolve, { once: true });
	ws.addEventListener("error", reject, { once: true });
});

let nextId = 1;
const waiting = new Map();
const pageErrors = [];
ws.addEventListener("message", (event) => {
	const message = JSON.parse(typeof event.data === "string" ? event.data : event.data.toString());
	if (message.method === "Runtime.exceptionThrown") {
		const details = message.params?.exceptionDetails;
		pageErrors.push(details?.exception?.description || details?.text || "unknown page error");
		return;
	}
	if (!message.id || !waiting.has(message.id)) return;
	const { resolve, reject } = waiting.get(message.id);
	waiting.delete(message.id);
	if (message.error) reject(new Error(JSON.stringify(message.error)));
	else resolve(message.result);
});
function send(method, params = {}) {
	const id = nextId++;
	return new Promise((resolve, reject) => {
		waiting.set(id, { resolve, reject });
		ws.send(JSON.stringify({ id, method, params }));
	});
}

async function evaluate(expression) {
	const result = await send("Runtime.evaluate", { expression, returnByValue: true, awaitPromise: true });
	if (result.exceptionDetails) {
		throw new Error(result.exceptionDetails.exception?.description || result.exceptionDetails.text || "evaluate failed");
	}
	return result.result?.value;
}

const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
async function waitFor(expression, { timeoutMs = 8000, intervalMs = 120 } = {}) {
	const deadline = Date.now() + timeoutMs;
	while (Date.now() < deadline) {
		let value = false;
		try { value = await evaluate(expression); } catch { value = false; }
		if (value) return true;
		await sleep(intervalMs);
	}
	return false;
}

let failures = 0;
function expect(name, condition, detail = "") {
	console.log(`${condition ? "PASS" : "FAIL"} ${name}${condition ? "" : ` — ${detail}`}`);
	if (!condition) failures += 1;
}

// Page-side probe: every drawn mesh in the stage scene, and the first of each
// kind this suite looks for (GLB file mesh, OBJ default material, FBX file
// mesh, clay material).
const sceneProbe = `(() => {
	let scene = window.__cozyclay?.shotCam;
	while (scene && !scene.isScene) scene = scene.parent;
	if (!scene) return { error: "no scene" };
	const meshes = [];
	scene.traverse((node) => {
		if (!node.isMesh || !node.material) return;
		const material = Array.isArray(node.material) ? node.material[0] : node.material;
		if (!material) return;
		const color = material.color;
		meshes.push({
			name: node.name,
			materialName: material.name,
			materialType: material.type,
			clayOwned: material.userData?.clayOwned === true,
			roughness: typeof material.roughness === "number" ? material.roughness : null,
			r: color ? color.r : null,
			g: color ? color.g : null,
			b: color ? color.b : null,
			castShadow: node.castShadow === true,
			placeholderGrey: color ? color.getHexString() === "c2c6c8" : false,
		});
	});
	const imported = meshes.find((mesh) => mesh.materialName === "Cube"
		|| (mesh.r !== null && Math.abs(mesh.r - 0.8) < 0.08 && mesh.g < 0.4)) ?? null;
	const objFile = meshes.find((mesh) => !mesh.clayOwned && !mesh.placeholderGrey && mesh.r > 0.9 && mesh.g > 0.9) ?? null;
	const fbxFile = meshes.find((mesh) => !mesh.clayOwned && !mesh.placeholderGrey && mesh.castShadow
		&& mesh.name === "Cube" && mesh.materialType === "MeshPhongMaterial") ?? null;
	const clay = meshes.find((mesh) => mesh.clayOwned) ?? null;
	return { count: meshes.length, imported, objFile, fbxFile, clay };
})()`;

const unitCubeRows = (min) => `[...document.querySelectorAll('.hierarchy-row')].filter((row) => /unit-cube/.test(row.textContent)).length >= ${min}`;
// A reload lands with the Props group folded, and clicking its row only
// selects it; unfold it through its toggle before counting rows.
const unfoldThenCount = (min) => `(() => {
	const wrap = document.querySelector('.hierarchy-row-wrap[data-node-id="props"]');
	if (wrap?.getAttribute('aria-expanded') === 'false') wrap.querySelector('.hierarchy-toggle')?.click();
	return ${unitCubeRows(min)};
})()`;
const rowTexts = "[...document.querySelectorAll('.hierarchy-row')].map((row) => row.textContent).filter((text) => /unit-cube/.test(text))";
const clickPropsRow = "[...document.querySelectorAll('.hierarchy-row')].find((row) => /Props|소품/.test(row.textContent))?.click()";
const fileInputSelector = (extension) => `input[type=file][accept*="${extension}"]`;
const inspectorReading = `(() => {
	const height = document.querySelector('.inspector-scroll input[data-field="mesh-height"]');
	const clay = document.querySelector('.inspector-scroll input[data-field="mesh-clay"]');
	return { height: height ? Number(height.value) : null, clay: clay ? clay.checked : null };
})()`;
const clickClay = "document.querySelector('.inspector-scroll input[data-field=\"mesh-clay\"]')?.click()";

async function waitReady() {
	for (let attempt = 0; attempt < 60; attempt += 1) {
		const ready = await evaluate("Boolean(window.__sceneHistory) && document.querySelectorAll('.hierarchy-row').length > 0").catch(() => false);
		if (ready) return true;
		await sleep(200);
	}
	return false;
}

async function reload() {
	await sleep(600);
	await send("Page.reload");
	for (let attempt = 0; attempt < 150; attempt += 1) {
		const painted = await evaluate("Boolean(document.querySelector('canvas'))").catch(() => false);
		if (painted) break;
		await sleep(200);
	}
	await waitReady();
}

async function pickFile(extension, path) {
	const { root } = await send("DOM.getDocument");
	const { nodeId } = await send("DOM.querySelector", { nodeId: root.nodeId, selector: fileInputSelector(extension) });
	if (nodeId) await send("DOM.setFileInputFiles", { nodeId, files: [path] });
	return nodeId;
}

function nearMetres(reading, target) {
	return typeof reading?.height === "number" && Math.abs(reading.height - target) <= 0.02;
}

await send("Page.enable");
await send("Runtime.enable");
await send("DOM.enable");
await waitReady();

try {
	await evaluate(clickPropsRow);
	await sleep(300);
	expect("the set offers a GLB import", await waitFor(`Boolean(document.querySelector('${fileInputSelector(".glb")}'))`));

	await pickFile(".glb", GLB_PATH);
	expect("a picked GLB becomes an object in the set", await waitFor(unitCubeRows(1), { timeoutMs: 10_000 }));

	const fresh = await evaluate(inspectorReading);
	expect("a fresh model stands 1 m tall", nearMetres(fresh, 1), JSON.stringify(fresh));
	expect("clay is off until asked for", fresh?.clay === false, JSON.stringify(fresh));

	const drawn = await waitFor(`Boolean((${sceneProbe}).imported)`, { timeoutMs: 12_000 });
	const probe = await evaluate(sceneProbe);
	expect("the file mesh is on stage, not the grey placeholder", drawn && Boolean(probe?.imported), JSON.stringify(probe));
	expect("the imported mesh casts a shadow", probe?.imported?.castShadow === true, JSON.stringify(probe?.imported));

	await evaluate(clickClay);
	expect("turning clay on replaces the file material", await waitFor(`Boolean((${sceneProbe}).clay)`, { timeoutMs: 4000 }));

	await evaluate(`(() => {
		const input = document.querySelector('.inspector-scroll input[data-field="mesh-height"]');
		if (!input) return;
		const setter = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value").set;
		setter.call(input, "0.5");
		input.dispatchEvent(new Event("input", { bubbles: true }));
		input.dispatchEvent(new Event("change", { bubbles: true }));
	})()`);
	await sleep(300);
	const resized = await evaluate(inspectorReading);
	expect("the inspector can set height to 0.5 m", nearMetres(resized, 0.5), JSON.stringify(resized));

	// Imported models live in the Content browser's Props folder (#527).
	await evaluate("document.querySelector('[data-testid=content-tab-content]')?.click(); document.querySelector('[data-testid=content-folder-props]')?.click()");
	const onShelf = await waitFor(
		"[...document.querySelectorAll('[data-testid=content-asset] .content-tile-name')].some((node) => /unit-cube/.test(node.textContent))",
		{ timeoutMs: 8000 },
	);
	expect("the Content Props folder lists the imported model", onShelf);

	await reload();
	await evaluate(clickPropsRow);
	expect(
		"the mesh object comes back after a reload",
		await waitFor(`${unitCubeRows(1)} || (() => { const probe = ${sceneProbe}; return Boolean(probe.imported || probe.clay); })()`, { timeoutMs: 15_000 }),
	);

	const objInput = await pickFile(".obj", OBJ_PATH);
	expect("the set offers an OBJ import on the same control", Boolean(objInput));
	expect("a picked OBJ becomes a second object in the set", await waitFor(unitCubeRows(2), { timeoutMs: 10_000 }));

	const freshObj = await evaluate(inspectorReading);
	expect("a fresh OBJ stands 1 m tall", nearMetres(freshObj, 1), JSON.stringify(freshObj));
	expect("a fresh OBJ has clay off", freshObj?.clay === false, JSON.stringify(freshObj));

	const objDrawn = await waitFor(`Boolean((${sceneProbe}).objFile)`, { timeoutMs: 12_000 });
	const objProbe = await evaluate(sceneProbe);
	expect("the OBJ file mesh is on stage, not the grey placeholder", objDrawn && Boolean(objProbe?.objFile), JSON.stringify(objProbe));

	await evaluate(clickClay);
	expect("turning clay on an OBJ replaces the default material", await waitFor(`Boolean((${sceneProbe}).clay)`, { timeoutMs: 4000 }));

	await reload();
	const objBack = await waitFor(unfoldThenCount(2), { timeoutMs: 15_000 });
	expect(
		"the OBJ object comes back after a reload next to the GLB",
		objBack,
		JSON.stringify({ rows: await evaluate(rowTexts).catch(() => null), probe: await evaluate(sceneProbe).catch(() => null) }),
	);

	const fbxInput = await pickFile(".fbx", FBX_PATH);
	expect("the set offers an FBX import on the same control", Boolean(fbxInput));
	expect("a picked FBX becomes a third object in the set", await waitFor(unfoldThenCount(3), { timeoutMs: 10_000 }));

	const freshFbx = await evaluate(inspectorReading);
	expect("a fresh FBX stands 1 m tall", nearMetres(freshFbx, 1), JSON.stringify(freshFbx));
	expect("a fresh FBX has clay off", freshFbx?.clay === false, JSON.stringify(freshFbx));

	const fbxDrawn = await waitFor(`Boolean((${sceneProbe}).fbxFile)`, { timeoutMs: 12_000 });
	const fbxProbe = await evaluate(sceneProbe);
	expect(
		"the FBX file mesh is on stage, not the grey placeholder",
		fbxDrawn && Boolean(fbxProbe?.fbxFile) && fbxProbe.fbxFile.castShadow === true,
		JSON.stringify(fbxProbe?.fbxFile ?? null),
	);

	await evaluate(clickClay);
	expect(
		"turning clay on an FBX replaces the file material",
		await waitFor(`(() => { const probe = ${sceneProbe}; return Boolean(probe.clay) && !probe.fbxFile; })()`, { timeoutMs: 4000 }),
	);

	await reload();
	const fbxBack = await waitFor(unfoldThenCount(3), { timeoutMs: 15_000 });
	expect(
		"the FBX object comes back after a reload next to the GLB and OBJ",
		fbxBack,
		JSON.stringify({ rows: await evaluate(rowTexts).catch(() => null), probe: await evaluate(sceneProbe).catch(() => null) }),
	);

	expect("no uncaught page errors", pageErrors.length === 0, pageErrors.join(" | "));
} finally {
	ws.close();
}

if (failures > 0) process.exit(1);
console.log("all mesh browser checks PASS");
