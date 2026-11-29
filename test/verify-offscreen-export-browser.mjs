#!/usr/bin/env node
// Export the same six-second authored project twice through the production
// WebGL + WebCodecs path. The encoded frame count must be exact, and every
// pre-encode RGBA hash must match by frame address.

import { SCENES_STORAGE_KEY } from "../src/scenes.js";

const cdpPort = process.env.CDP_PORT ?? "9222";
const targets = await (await fetch(`http://127.0.0.1:${cdpPort}/json`)).json();
const target = targets.find((entry) => entry.type === "page" && entry.webSocketDebuggerUrl);
if (!target) throw new Error("No page target on the QA browser");

const socket = new WebSocket(target.webSocketDebuggerUrl);
await new Promise((resolve, reject) => {
	socket.addEventListener("open", resolve, { once: true });
	socket.addEventListener("error", reject, { once: true });
});

let nextId = 0;
const pending = new Map();
const pageErrors = [];
socket.addEventListener("message", (event) => {
	const message = JSON.parse(event.data);
	if (message.method === "Runtime.exceptionThrown") {
		const details = message.params?.exceptionDetails;
		pageErrors.push(details?.exception?.description ?? details?.text ?? "page error");
		return;
	}
	const request = pending.get(message.id);
	if (!request) return;
	pending.delete(message.id);
	if (message.error) request.reject(new Error(JSON.stringify(message.error)));
	else request.resolve(message.result);
});

function send(method, params = {}) {
	const id = ++nextId;
	return new Promise((resolve, reject) => {
		pending.set(id, { resolve, reject });
		socket.send(JSON.stringify({ id, method, params }));
	});
}

async function evaluate(expression) {
	const result = await send("Runtime.evaluate", { expression, returnByValue: true, awaitPromise: true });
	if (result.exceptionDetails) {
		throw new Error(result.exceptionDetails.exception?.description ?? "evaluate failed");
	}
	return result.result.value;
}

async function waitFor(expression, timeoutMs = 15000) {
	const deadline = Date.now() + timeoutMs;
	while (Date.now() < deadline) {
		try {
			if (await evaluate(expression)) return true;
		} catch {
			// Not ready yet: the page may be mid-navigation.
		}
		await new Promise((resolve) => setTimeout(resolve, 100));
	}
	return false;
}

let failures = 0;
function expect(name, condition, detail = "") {
	if (condition) {
		console.log(`PASS ${name}`);
	} else {
		console.log(`FAIL ${name} — ${detail}`);
		failures += 1;
	}
}

await send("Runtime.enable");
await send("Page.enable");
await send("Page.navigate", { url: process.env.QA_URL ?? "http://127.0.0.1:5180/app/" });
await waitFor(`location.href.startsWith("http")`);
await evaluate(`(() => {
	const shot = {
		id: "export-qa-shot",
		name: "Six second move",
		startFrame: 0,
		endFrame: 143,
		cameraKeys: [
			{ frame: 0, framing: { pos: { x: 0, y: 1.6, z: 3 }, yaw: 0, pitch: -0.08, fovDeg: 45 } },
			{ frame: 143, framing: { pos: { x: 1.4, y: 1.8, z: 2.5 }, yaw: -0.38, pitch: -0.12, fovDeg: 38 } },
		],
		camera: { mode: "keys" },
	};
	const document = {
		version: 4,
		activeSceneId: "scene-export-qa",
		scenes: [{
			id: "scene-export-qa",
			name: "EXPORT QA",
			objects: [],
			shotDocument: { version: 4, frameCount: 144, shots: [shot], waypoints: [] },
			stage: {
				characters: [{ id: "char-a", model: "y-bot-tpose", x: 0, z: 0, rot: 0, hidden: false, pose: null, subject: "a person" }],
				hasCharSheet: false,
				shotAspect: "16:9",
			},
		}],
	};
	localStorage.clear(); localStorage.setItem('cozyclay.shell.agent-pane.v1','folded');
	localStorage.setItem("cozyclay.locale", "en");
	localStorage.setItem("${SCENES_STORAGE_KEY}", JSON.stringify(document));
})()`);
await send("Page.reload");
expect(
	"six-second project and offscreen exporter become ready",
	await waitFor("Boolean(window.__cozyclay?.rigA && window.__exportOffscreen && window.__captureFrame)", 20000),
);
const frameBefore = await evaluate("window.__cozyclay.tlFrame");
const first = await evaluate("window.__exportOffscreen({ startFrame: 0, endFrame: 143 })");
const second = await evaluate("window.__exportOffscreen({ startFrame: 0, endFrame: 143, probeMetadata: true })");
const frameAfter = await evaluate("window.__cozyclay.tlFrame");
expect("first export addresses 144 frames", first.frameCount === 144 && first.hashes?.length === 144, JSON.stringify({ frameCount: first.frameCount, hashes: first.hashes?.length }));
expect("both exports encode exactly 144 frames", first.encodedFrameCount === 144 && second.encodedFrameCount === 144, JSON.stringify({ first: first.encodedFrameCount, second: second.encodedFrameCount }));
const mismatches = (first.hashes ?? []).map((hash, index) => (hash === second.hashes?.[index] ? -1 : index)).filter((index) => index >= 0);
expect("pre-encode RGBA hashes match by frame address", mismatches.length === 0, `${JSON.stringify(mismatches.slice(0, 20))} of ${mismatches.length}`);
expect("the moving camera produces distinct frames", new Set(first.hashes ?? []).size > 1, `${new Set(first.hashes ?? []).size} distinct`);
expect("export leaves the playback head where it was", frameBefore === frameAfter, JSON.stringify({ frameBefore, frameAfter }));
expect("both exports produce non-empty MP4 files", first.mimeType === "video/mp4" && first.blobSize > 0 && second.blobSize > 0, JSON.stringify({ first: first.blobSize, second: second.blobSize }));
expect("browser reads exact six-second MP4 metadata", Math.abs(second.metadata?.duration - 6) < 0.001 && second.metadata?.width === 1920 && second.metadata?.height === 1080, JSON.stringify(second.metadata));
expect("no uncaught page errors", pageErrors.length === 0, pageErrors.join(" | "));
socket.close();
if (failures > 0) process.exit(1);
console.log(`all offscreen export browser checks PASS: 6 seconds, ${first.frameCount} frames, identical hashes across two runs`);
