#!/usr/bin/env node
/**
 * Image cutouts ("cards"), end to end in a real browser.
 *
 * The record maths lives in test/verify-scene-objects.mjs and the import path
 * in test/verify-scene-assets.mjs, both in node. This file proves what only a
 * running page can: a picked file decodes, is stored in IndexedDB, comes back
 * as a texture, and hangs on a card of the right metric size, the right way up.
 * It drives Chrome over CDP and hands a real file to a real <input type="file">.
 *
 * Run: `npm run dev:ui` in one shell, then
 * `QA_URL=http://127.0.0.1:5180/app/ npm run qa:browser -- node test/verify-cutout-browser.mjs`.
 * The QA browser defaults to the studio route (`/app/`), not the landing page.
 */
import { deflateSync } from "node:zlib";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

// ---- a small PNG, built by hand ----------------------------------------

const CRC_TABLE = (() => {
	const table = new Uint32Array(256);
	for (let n = 0; n < 256; n += 1) {
		let c = n;
		for (let k = 0; k < 8; k += 1) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
		table[n] = c >>> 0;
	}
	return table;
})();

function crc32(bytes) {
	let crc = 0xffffffff;
	for (const byte of bytes) crc = CRC_TABLE[(crc ^ byte) & 0xff] ^ (crc >>> 8);
	return (crc ^ 0xffffffff) >>> 0;
}

function chunk(type, data) {
	const length = Buffer.alloc(4);
	length.writeUInt32BE(data.length);
	const body = Buffer.concat([Buffer.from(type, "ascii"), data]);
	const crc = Buffer.alloc(4);
	crc.writeUInt32BE(crc32(body));
	return Buffer.concat([length, body, crc]);
}

// Non-square (an aspect bug shows) and red over green (an upside-down card
// shows). The outer columns are fully transparent, so the alpha cut has work.
function testPng(width = 120, height = 240) {
	const header = Buffer.alloc(13);
	header.writeUInt32BE(width, 0);
	header.writeUInt32BE(height, 4);
	header[8] = 8; // bit depth
	header[9] = 6; // colour type: RGBA
	header[10] = 0; // compression
	header[11] = 0; // filter method
	header[12] = 0; // no interlace
	const stride = width * 4 + 1;
	const raw = Buffer.alloc(stride * height);
	for (let y = 0; y < height; y += 1) {
		const row = y * stride;
		raw[row] = 0; // filter type: none
		for (let x = 0; x < width; x += 1) {
			const at = row + 1 + x * 4;
			if (x < 0.2 * width || x > 0.8 * width) continue;
			const top = y < height / 2;
			raw[at] = top ? 220 : 30;
			raw[at + 1] = top ? 40 : 200;
			raw[at + 2] = 40;
			raw[at + 3] = 255;
		}
	}
	return Buffer.concat([
		Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]),
		chunk("IHDR", header),
		chunk("IDAT", deflateSync(raw)),
		chunk("IEND", Buffer.alloc(0)),
	]);
}

// ---- CDP ---------------------------------------------------------------

const port = Number(process.env.CDP_PORT || 9222);
const targets = await (await fetch(`http://127.0.0.1:${port}/json`)).json();
const target = targets.find((entry) => entry.type === "page" && entry.webSocketDebuggerUrl);
if (!target) throw new Error("no page target on the QA browser");

const ws = new WebSocket(target.webSocketDebuggerUrl);
await new Promise((resolve, reject) => {
	ws.addEventListener("open", resolve, { once: true });
	ws.addEventListener("error", reject, { once: true });
});

let nextId = 1;
const pending = new Map();
const pageErrors = [];
ws.addEventListener("message", (event) => {
	const message = JSON.parse(typeof event.data === "string" ? event.data : event.data.toString());
	if (message.method === "Runtime.exceptionThrown") {
		const details = message.params?.exceptionDetails || {};
		pageErrors.push(details.exception?.description || details.text);
		return;
	}
	if (!message.id || !pending.has(message.id)) return;
	const { resolve, reject } = pending.get(message.id);
	pending.delete(message.id);
	if (message.error) reject(new Error(JSON.stringify(message.error)));
	else resolve(message.result);
});

function send(method, params = {}) {
	const id = nextId;
	nextId += 1;
	return new Promise((resolve, reject) => {
		pending.set(id, { resolve, reject });
		ws.send(JSON.stringify({ id, method, params }));
	});
}

async function evaluate(expression) {
	const result = await send("Runtime.evaluate", { expression, returnByValue: true, awaitPromise: true });
	if (result.exceptionDetails) {
		throw new Error(result.exceptionDetails.exception?.description || "Runtime.evaluate failed");
	}
	return result.result?.value;
}

const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

async function waitFor(expression, { timeoutMs = 8000, intervalMs = 120 } = {}) {
	const deadline = Date.now() + timeoutMs;
	while (Date.now() < deadline) {
		try {
			if (await evaluate(expression)) return true;
		} catch {
			// not ready yet
		}
		await sleep(intervalMs);
	}
	return false;
}

let failures = 0;
function expect(name, condition, detail = "") {
	console.log(condition ? `PASS ${name}` : `FAIL ${name} — ${detail}`);
	if (!condition) failures += 1;
}

async function waitForStudio() {
	for (let i = 0; i < 60; i += 1) {
		const ready = await evaluate("Boolean(window.__sceneHistory) && document.querySelectorAll('.hierarchy-row').length > 0").catch(() => false);
		if (ready) return;
		await sleep(200);
	}
}

await send("Page.enable");
await send("Runtime.enable");
await send("DOM.enable");
await waitForStudio();

const dir = mkdtempSync(join(tmpdir(), "cozyclay-cutout-"));
const pngPath = join(dir, "Doorway.png");
writeFileSync(pngPath, testPng());

const FILE_INPUT = 'input[type=file][accept*="image/png"]';

try {
	// ---- import -----------------------------------------------------------
	await evaluate(`(() => {
		const row = [...document.querySelectorAll('.hierarchy-row')].find((el) => /Props|소품/.test(el.textContent || ''));
		row?.click();
		return Boolean(row);
	})()`);
	await sleep(300);
	const offersImport = await waitFor(`Boolean(document.querySelector(${JSON.stringify(FILE_INPUT)}))`);
	expect("the set offers an image import", offersImport);

	const { root } = await send("DOM.getDocument");
	const { nodeId } = await send("DOM.querySelector", { nodeId: root.nodeId, selector: FILE_INPUT });
	await send("DOM.setFileInputFiles", { nodeId, files: [pngPath] });

	const imported = await waitFor(
		"[...document.querySelectorAll('.hierarchy-row')].some((el) => (el.textContent || '').includes('Doorway'))",
		{ timeoutMs: 10000 },
	);
	expect("a picked image becomes an object in the set", imported);

	// ---- inspector --------------------------------------------------------
	await waitFor("Boolean(document.querySelector('.inspector-scroll input[data-field=\"cutout-height\"]'))");
	const inspector = await evaluate(`(() => {
		const height = document.querySelector('.inspector-scroll input[data-field="cutout-height"]');
		const width = document.querySelector('.inspector-scroll input[data-field="cutout-width"]');
		return { height: height ? Number(height.value) : null, width: width ? Number(width.value) : null };
	})()`);
	expect("a fresh card stands at the figure's height", inspector.height === 1.8, JSON.stringify(inspector));
	expect(
		"the card's width comes from the picture, not a guess",
		inspector.width !== null && Math.abs(inspector.width - 0.9) < 0.01,
		JSON.stringify(inspector),
	);

	// ---- the card in the scene ---------------------------------------------
	const card = await evaluate(`(() => {
		let scene = window.__cozyclay?.shotCam;
		while (scene && !scene.isScene) scene = scene.parent;
		if (!scene) return { error: 'no scene' };
		let mesh = null;
		scene.traverse((node) => {
			if (!mesh && node.isMesh && node.userData && 'cutoutTexture' in node.userData) mesh = node;
		});
		if (!mesh) return { error: 'no cutout mesh' };
		const material = mesh.material;
		const map = material.map;
		return {
			hasTexture: Boolean(map),
			textureWidth: map?.image?.width ?? null,
			textureHeight: map?.image?.height ?? null,
			flipY: map ? map.flipY : null,
			alphaTest: material.alphaTest,
			transparent: material.transparent,
			depthWrite: material.depthWrite,
			side: material.side,
			geometryWidth: mesh.geometry?.parameters?.width,
			geometryHeight: mesh.geometry?.parameters?.height,
			baseY: mesh.position.y,
			castShadow: mesh.castShadow,
		};
	})()`);
	expect("the imported picture is on the card", card.hasTexture === true, JSON.stringify(card));
	expect("the texture is the picture that was imported", card.textureWidth === 120 && card.textureHeight === 240, JSON.stringify(card));
	expect("the picture is not hung upside down", card.flipY === false, JSON.stringify(card));
	// 0.15, not 0.5: with alphaToCoverage spending the canvas's MSAA samples
	// on the silhouette, the test only has to reject what is genuinely
	// nothing — 0.5 would kill half-lit edge pixels the coverage pass resolves.
	expect(
		"the card is alpha-cut, so it still writes depth",
		card.alphaTest === 0.15 && card.transparent === false && card.depthWrite === true,
		JSON.stringify(card),
	);
	expect(
		"the card is metric: 1.8 m tall, 0.9 m wide",
		Math.abs(card.geometryHeight - 1.8) < 1e-6 && Math.abs(card.geometryWidth - 0.9) < 1e-6,
		JSON.stringify(card),
	);
	expect("the card stands on the floor rather than through it", Math.abs(card.baseY - 0.9) < 1e-6, JSON.stringify(card));
	expect("a card seen edge-on is still a card", card.side === 2, JSON.stringify(card));

	// ---- resize -------------------------------------------------------------
	await evaluate(`(() => {
		const input = document.querySelector('.inspector-scroll input[data-field="cutout-height"]');
		if (!input) return false;
		const setter = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value').set;
		setter.call(input, '3.6');
		input.dispatchEvent(new Event('change', { bubbles: true }));
		input.dispatchEvent(new Event('input', { bubbles: true }));
		return true;
	})()`);
	await sleep(400);
	const resized = await evaluate(`(() => {
		let scene = window.__cozyclay?.shotCam;
		while (scene && !scene.isScene) scene = scene.parent;
		let mesh = null;
		scene?.traverse((node) => {
			if (!mesh && node.isMesh && node.userData && 'cutoutTexture' in node.userData) mesh = node;
		});
		if (!mesh) return null;
		return { width: mesh.geometry?.parameters?.width, height: mesh.geometry?.parameters?.height };
	})()`);
	expect(
		"editing the height rebuilds the card's width with it",
		resized !== null && Math.abs(resized.height - 3.6) < 1e-6 && Math.abs(resized.width - 1.8) < 1e-6,
		JSON.stringify(resized),
	);

	// ---- persistence ----------------------------------------------------------
	await send("Page.reload");
	for (let i = 0; i < 150; i += 1) {
		const hasCanvas = await evaluate("Boolean(document.querySelector('canvas'))").catch(() => false);
		if (hasCanvas) break;
		await sleep(200);
	}
	await waitForStudio();
	const restored = await waitFor(`(() => {
		let scene = window.__cozyclay?.shotCam;
		while (scene && !scene.isScene) scene = scene.parent;
		if (!scene) return false;
		let found = false;
		scene.traverse((node) => {
			if (node.isMesh && node.userData && 'cutoutTexture' in node.userData && node.material?.map) found = true;
		});
		return found;
	})()`, { timeoutMs: 15000 });
	expect("the card and its picture come back after a reload", restored);

	expect("no uncaught page errors", pageErrors.length === 0, pageErrors.join(" | "));
} finally {
	rmSync(dir, { recursive: true, force: true });
	ws.close();
}

if (failures > 0) process.exit(1);
console.log("all cutout browser checks PASS");
