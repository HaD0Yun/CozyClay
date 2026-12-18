#!/usr/bin/env node
// Image cutouts end to end in a running Studio: a picked PNG decodes, is stored,
// comes back as a texture, hangs on a card of the right metric size and the right
// way up, and survives a reload. Record maths and the import path have their own
// node tests (verify-scene-objects, verify-scene-assets); this covers the page.
// Start the UI with `npm run dev:ui`, then:
//   QA_URL=http://127.0.0.1:5180/app/ npm run qa:browser -- node test/verify-cutout-browser.mjs
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { deflateSync } from "node:zlib";
import { assetCapture } from "./kernel/asset-capture.mjs";

const port = Number(process.env.CDP_PORT || 9222);
const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

// ---- the test image -------------------------------------------------------

const CRC_TABLE = Array.from({ length: 256 }, (_, n) => {
	let c = n;
	for (let k = 0; k < 8; k += 1) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
	return c >>> 0;
});

function crc32(bytes) {
	let c = 0xffffffff;
	for (const byte of bytes) c = CRC_TABLE[(c ^ byte) & 0xff] ^ (c >>> 8);
	return (c ^ 0xffffffff) >>> 0;
}

function chunk(type, data) {
	const body = Buffer.concat([Buffer.from(type, "ascii"), data]);
	const length = Buffer.alloc(4);
	length.writeUInt32BE(data.length);
	const checksum = Buffer.alloc(4);
	checksum.writeUInt32BE(crc32(body));
	return Buffer.concat([length, body, checksum]);
}

// Tall, not square, so an aspect bug shows; red over green, so a flipped card shows.
function doorwayPng(width, height) {
	const header = Buffer.alloc(13);
	header.writeUInt32BE(width, 0);
	header.writeUInt32BE(height, 4);
	header[8] = 8; // bit depth
	header[9] = 6; // RGBA
	const rowBytes = 1 + width * 4;
	const raw = Buffer.alloc(rowBytes * height);
	for (let y = 0; y < height; y += 1) {
		raw[y * rowBytes] = 0; // no filter
		const colour = y < height / 2 ? [220, 40, 40] : [30, 200, 40];
		for (let x = 0; x < width; x += 1) {
			if (x < width * 0.2 || x >= width * 0.8) continue;
			raw.set([...colour, 255], y * rowBytes + 1 + x * 4);
		}
	}
	const signature = Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]);
	return Buffer.concat([signature, chunk("IHDR", header), chunk("IDAT", deflateSync(raw)), chunk("IEND", Buffer.alloc(0))]);
}

// ---- DevTools connection --------------------------------------------------

const targets = await (await fetch(`http://127.0.0.1:${port}/json`)).json();
const target = targets.find((entry) => entry.type === "page" && entry.webSocketDebuggerUrl);
if (!target) throw new Error(`no page target on DevTools port ${port}`);
const ws = new WebSocket(target.webSocketDebuggerUrl);
await new Promise((resolve, reject) => {
	ws.onopen = resolve;
	ws.onerror = reject;
});

let nextId = 0;
const waiting = new Map();
const pageErrors = [];
ws.onmessage = ({ data }) => {
	const message = JSON.parse(data);
	if (message.id && waiting.has(message.id)) {
		const { resolve, reject } = waiting.get(message.id);
		waiting.delete(message.id);
		if (message.error) reject(new Error(`${message.error.message} (${message.error.code})`));
		else resolve(message.result);
		return;
	}
	if (message.method === "Runtime.exceptionThrown") {
		const details = message.params.exceptionDetails;
		pageErrors.push(details.exception?.description || details.text);
	}
};

function send(method, params = {}) {
	return new Promise((resolve, reject) => {
		nextId += 1;
		waiting.set(nextId, { resolve, reject });
		ws.send(JSON.stringify({ id: nextId, method, params }));
	});
}

async function evaluate(expression) {
	const result = await send("Runtime.evaluate", { expression, awaitPromise: true, returnByValue: true });
	if (result.exceptionDetails) throw new Error(result.exceptionDetails.exception?.description || result.exceptionDetails.text);
	return result.result?.value;
}

// An expression that throws counts as not yet true.
async function waitFor(expression, ms = 8000) {
	const deadline = Date.now() + ms;
	while (Date.now() < deadline) {
		try {
			if (await evaluate(expression)) return true;
		} catch { /* not there yet */ }
		await sleep(100);
	}
	return false;
}

// ---- reporting ------------------------------------------------------------

let failures = 0;
function check(name, ok, detail) {
	if (ok) {
		console.log(`PASS ${name}`);
		return;
	}
	failures += 1;
	console.log(`FAIL ${name} - ${JSON.stringify(detail)}`);
}
const near = (value, expected, tolerance) => typeof value === "number" && Math.abs(value - expected) <= tolerance;

// ---- page probes ----------------------------------------------------------

const STUDIO_READY = "!window.__qaLeaving && !!window.__cozyclayKernelView?.state()?.doc?.scene && document.querySelectorAll('.hierarchy-row').length > 0";
const PNG_INPUT = `document.querySelector('.props-drop input[type=file][accept*="image/png"]')`;
const rowWith = (words) => `[...document.querySelectorAll('.hierarchy-row')].find((row) => ${JSON.stringify(words)}.some((word) => row.textContent.includes(word)))`;
const field = (name) => `document.querySelector('.inspector-scroll [data-field=${name}]')`;

// The page's draw reader marks only the actual card with the uploaded id.
const CARD = `(() => {
	const v = window.__cozyclayKernelView;
	const object = v.state().doc.scene.objects.find(o => o.renderer === "cutout");
	return object?.assetId && v.draw().items.find(i => i.owner?.cutoutTexture === object.assetId && i.geometry?.box);
})()`;
const CARD_FACTS = `(async () => {
	const card = ${CARD};
	if (!card) return null;
	const { assetRecord } = await import("/src/kernel/sh-assets.js");
	const image = await assetRecord(card.owner.cutoutTexture);
	const box = card.geometry.box;
	return {
		hasMap: !!image && card.materials[0].type === "MeshStandardMaterial",
		imageWidth: image?.width, imageHeight: image?.height,
		width: box[3] - box[0], height: box[4] - box[1], y: card.world[13],
	};
})()`;
const upright = ({ top, bottom }) => top[0] > top[1] * 2 && bottom[1] > bottom[0] * 2;
const cutOut = ({ top, border, outside }) => border.every((v, i) => near(v, outside[i], 6)) && Math.abs(top[1] - border[1]) > 12;

async function click(expression) {
	const point = await evaluate(`(() => {
		const el = ${expression};
		if (!el) return null;
		el.scrollIntoView({ block: "center" });
		const r = el.getBoundingClientRect();
		return { x: r.x + r.width / 2, y: r.y + r.height / 2 };
	})()`);
	if (!point) throw new Error(`nothing to click for ${expression}`);
	for (const type of ["mousePressed", "mouseReleased"]) {
		await send("Input.dispatchMouseEvent", { type, x: point.x, y: point.y, button: "left", buttons: type === "mousePressed" ? 1 : 0, clickCount: 1 });
	}
}

// React only sees an edit made through the native value setter.
function typeInto(expression, value) {
	return evaluate(`(() => {
		const input = ${expression};
		input.focus();
		const setter = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value").set;
		setter.call(input, ${JSON.stringify(value)});
		input.dispatchEvent(new Event("change", { bubbles: true }));
		input.dispatchEvent(new Event("input", { bubbles: true }));
		return true;
	})()`);
}

async function waitForStudio() {
	await waitFor(STUDIO_READY, 12000);
}

// ---- the run --------------------------------------------------------------

const folder = mkdtempSync(join(tmpdir(), "cozyclay-cutout-"));
try {
	const pngPath = join(folder, "Doorway.png");
	writeFileSync(pngPath, doorwayPng(120, 240));

	await send("Page.enable");
	await send("Runtime.enable");
	await send("DOM.enable");
	await waitForStudio();

	// Import
	await click(rowWith(["Props", "소품"]));
	check("the Props row offers a PNG file input", await waitFor(`!!${PNG_INPUT}`), "no file input accepting image/png");

	const { root } = await send("DOM.getDocument", { depth: 0 });
	await evaluate(`(${PNG_INPUT})?.setAttribute("data-qa-cutout-input", ""), true`);
	const { nodeId } = await send("DOM.querySelector", { nodeId: root.nodeId, selector: "[data-qa-cutout-input]" });
	if (!nodeId) throw new Error("the PNG file input is gone before the file could be handed to it");
	await send("DOM.setFileInputFiles", { nodeId, files: [pngPath] });
	check("the picked PNG becomes a Doorway row", await waitFor(`!!${rowWith(["Doorway"])}`, 10000), "no Doorway row within 10 s");

	// Inspector: the new card is normally selected; select it when it is not.
	if (!await waitFor(`!!${field("cutout-height")}`, 3000)) await click(rowWith(["Doorway"]));
	await waitFor(`!!${field("cutout-height")}`);
	const fields = await evaluate(`({ height: Number(${field("cutout-height")}?.value), width: Number(${field("cutout-width")}?.value) })`);
	check("a fresh card is 1.8 m tall", near(fields.height, 1.8, 1e-9), fields);
	check("the card width follows the picture aspect", near(fields.width, 0.9, 0.01), fields);

	// The card in the 3D scene
	await waitFor(`!!(${CARD})`);
	const card = (await evaluate(CARD_FACTS)) || {};
	check("the card material has a texture map", card.hasMap === true, card);
	check("the texture image is 120 by 240", card.imageWidth === 120 && card.imageHeight === 240, card);
	const front = await evaluate(assetCapture("cutout"));
	const back = await evaluate(assetCapture("cutout", true));
	check("red stays above green on the uploaded card", upright(front), front);
	// cc-viewport/tests/imported_assets.rs also checks the threshold and depth flags.
	check("the transparent strip reveals the background", cutOut(front), front);
	check("the back of the card is textured and alpha cut", upright(back) && cutOut(back), back);
	check("the card geometry is 0.9 by 1.8", near(card.height, 1.8, 1e-6) && near(card.width, 0.9, 1e-6), card);
	check("the card stands on the floor", near(card.y, 0.9, 1e-6), card);

	// Resize
	await typeInto(field("cutout-height"), "3.6");
	await waitFor(`(async () => (await ${CARD_FACTS})?.height > 3)()`, 4000);
	const resized = (await evaluate(CARD_FACTS)) || {};
	check("a height edit rebuilds the card at 1.8 by 3.6", near(resized.height, 3.6, 1e-6) && near(resized.width, 1.8, 1e-6), resized);

	await evaluate(`${field("cutout-height")}.blur()`);
	await waitFor("window.__sceneHistory().settled");
	await sleep(600);

	// Persistence
	await evaluate("window.__qaLeaving = true");
	await send("Page.reload");
	await waitForStudio();
	const restored = await waitFor(`!!(${CARD})`, 15000);
	check("the textured card survives a reload", restored, "no textured cutout mesh within 15 s");

	const saved = await evaluate(CARD_FACTS);
	check("the restored card keeps its size and aspect", near(saved?.height, 3.6, 1e-6) && near(saved?.width, 1.8, 1e-6), saved);
	const pixels = await evaluate(assetCapture("cutout"));
	check("the saved image keeps its orientation and transparency", upright(pixels) && cutOut(pixels), pixels);

	// Errors
	check("no uncaught page errors", pageErrors.length === 0, pageErrors);
} finally {
	rmSync(folder, { recursive: true, force: true });
	ws.close();
}

if (failures) process.exit(1);
console.log("all cutout browser checks PASS");
process.exit(0);
