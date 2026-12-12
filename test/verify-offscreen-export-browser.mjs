#!/usr/bin/env node
// The production offscreen exporter (WebGL render, WebCodecs encode, MP4 mux)
// renders the same six-second project twice. The encoded frame count must be
// exact and every frame's pre-encode RGBA hash must match between the runs.
//
// Run: `npm run dev:ui` in one shell, then
//   QA_URL=http://127.0.0.1:5180/app/ node tools/qa-browser.mjs -- \
//     node test/verify-offscreen-export-browser.mjs

import { SCENES_STORAGE_KEY } from "../src/scenes.js";

const SECONDS = 6;
const FRAMES = 144;
const appUrl = process.env.QA_URL ?? "http://127.0.0.1:5180/app/";
const port = Number(process.env.CDP_PORT || 9222);
const targets = await (await fetch(`http://127.0.0.1:${port}/json`)).json();
const target = targets.find((entry) => entry.type === "page" && entry.webSocketDebuggerUrl);
if (!target) throw new Error(`no page target on the QA browser at CDP port ${port}`);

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

const project = {
	version: 4,
	activeSceneId: "scene-export-qa",
	scenes: [{
		id: "scene-export-qa",
		name: "EXPORT QA",
		objects: [],
		shotDocument: {
			version: 4,
			frameCount: FRAMES,
			waypoints: [],
			shots: [{
				id: "export-qa-shot",
				name: "Six second move",
				startFrame: 0,
				endFrame: FRAMES - 1,
				camera: { mode: "keys" },
				cameraKeys: [
					{ frame: 0, framing: { pos: { x: 0, y: 1.6, z: 3 }, yaw: 0, pitch: -0.08, fovDeg: 45 } },
					{ frame: FRAMES - 1, framing: { pos: { x: 1.4, y: 1.8, z: 2.5 }, yaw: -0.38, pitch: -0.12, fovDeg: 38 } },
				],
			}],
		},
		stage: {
			characters: [{ id: "char-a", model: "y-bot-tpose", x: 0, z: 0, rot: 0, hidden: false, pose: null, subject: "a person" }],
			hasCharSheet: false,
			shotAspect: "16:9",
		},
	}],
};

let firstFrameCount;
try {
	await call("Runtime.enable");
	await call("Page.enable");
	await call("Page.navigate", { url: appUrl });
	await until("location.href.startsWith('http')", 20000);
	await evaluate(`(() => {
		localStorage.clear();
		localStorage.setItem("cozyclay.shell.agent-pane.v1", "folded");
		localStorage.setItem("cozyclay.locale", "en");
		localStorage.setItem(${JSON.stringify(SCENES_STORAGE_KEY)}, ${JSON.stringify(JSON.stringify(project))});
	})()`);
	await call("Page.reload");

	check("six-second project and offscreen exporter become ready", await until(
		`window.__cozyclay?.frameCount === ${FRAMES} && window.__cozyclayKernelView?.info().opened && typeof window.__exportOffscreen === 'function' && typeof window.__cozyclayKernelExport?.still === 'function'`,
		20000,
	));

	const range = `startFrame: 0, endFrame: ${FRAMES - 1}`;
	const headBefore = await evaluate("window.__cozyclay.tlFrame");
	const first = await evaluate(`window.__exportOffscreen({ ${range} })`);
	const second = await evaluate(`window.__exportOffscreen({ ${range}, probeMetadata: true })`);
	const headAfter = await evaluate("window.__cozyclay.tlFrame");

	firstFrameCount = first?.frameCount;
	const firstHashes = first?.hashes ?? [];
	const secondHashes = second?.hashes ?? [];
	check("first export addresses 144 frames", first?.frameCount === FRAMES && firstHashes.length === FRAMES,
		JSON.stringify({ frameCount: first?.frameCount, hashes: firstHashes.length }));
	check("both exports encode exactly 144 frames",
		first?.encodedFrameCount === FRAMES && second?.encodedFrameCount === FRAMES,
		JSON.stringify({ first: first?.encodedFrameCount, second: second?.encodedFrameCount }));
	const mismatches = [];
	for (let index = 0; index < Math.max(firstHashes.length, secondHashes.length); index++) {
		if (firstHashes[index] !== secondHashes[index]) mismatches.push(index);
	}
	check("pre-encode RGBA hashes match by frame address", mismatches.length === 0,
		JSON.stringify({ indexes: mismatches.slice(0, 20), count: mismatches.length }));
	check("the moving camera produces distinct frames", new Set(firstHashes).size > 1,
		`${new Set(firstHashes).size} distinct hash(es)`);
	check("export leaves the playback head where it was", headBefore === headAfter,
		JSON.stringify({ before: headBefore, after: headAfter }));
	check("both exports produce non-empty MP4 files",
		first?.mimeType === "video/mp4" && first?.blobSize > 0 && second?.blobSize > 0,
		JSON.stringify({ mimeType: first?.mimeType, first: first?.blobSize, second: second?.blobSize }));
	const metadata = second?.metadata;
	check("browser reads exact six-second MP4 metadata",
		Math.abs((metadata?.duration ?? Infinity) - SECONDS) <= 0.001 && metadata?.width === 1920 && metadata?.height === 1080,
		JSON.stringify(metadata ?? null));
	check("no uncaught page errors", pageErrors.length === 0, pageErrors.join(" | "));
} finally {
	socket.close();
}

if (failed) process.exit(1);
console.log(`all offscreen export browser checks PASS: ${SECONDS} seconds, ${firstFrameCount} frames, hashes identical across two runs`);
