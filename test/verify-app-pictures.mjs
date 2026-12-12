#!/usr/bin/env node
// src/kernel/app-pictures.js against a stand-in app (window.ipc answering through window.__cozyclayAppAnswer, as
// native/app does): an answered video becomes the page export's result with the file as a Blob; a refusal answers
// null (the caller draws it the page's way) and says why in the console; what the page hands over.
import assert from "node:assert/strict";

globalThis.window = globalThis;
const asked = [];
let answer = () => [false, "no device here"];
window.ipc = {
	postMessage(text) {
		const { id, method, params } = JSON.parse(text);
		// the stage's own hello (src/kernel/app-stage.js, posted when the viewport module loads) is not this part's
		if (method.startsWith("native.")) asked.push({ method, params });
		setTimeout(() => window.__cozyclayAppAnswer(id, ...answer(method)), 0);
	},
};
const warned = [];
console.warn = (...args) => warned.push(args.join(" "));
console.info = () => {};

const { appVideo, appStillPng } = await import("../src/kernel/app-pictures.js");

window.__COZYCLAY_APP__ = { nativeVideo: true };
// a refusal: null and the reason in the console, never a thrown error
assert.equal(await appVideo({ document: "{}", startFrame: 0, endFrame: 1, fps: 24, width: 2, height: 2 }), null);
assert.equal(await appStillPng({ document: "{}", request: { frame: 3 } }), null);
assert.equal(warned.length, 2);
assert.ok(warned.every((w) => w.includes("no device here") && w.includes("the page draws it")), warned.join("\n"));

// the page hands over the document, the frames and view settings, its launch look and its overlay settings
assert.deepEqual(Object.keys(asked[0].params).sort(), ["document", "endFrame", "fps", "height", "launch", "overlays", "shotId", "startFrame", "toon", "view", "width"]);
assert.equal(asked[0].method, "native.video");
assert.equal(asked[0].params.view, "timeline");
assert.deepEqual(asked[0].params.overlays, { physics: { com: false, support: false, arc: false, trail: false }, active: null });
assert.equal(asked[1].method, "native.still");
assert.deepEqual(asked[1].params.request, { frame: 3 });

// an answered video: exportOffscreenVideo's fields, the file as a Blob, what drew it kept apart
answer = (method) => (method === "native.video"
	? [true, { sign: "s", renderer: { backend: "Metal" }, encoder: "e", ms: { total: 1 }, bytes: 3, mp4: btoa("abc"), startFrame: 0, endFrame: 1, frameCount: 2, fps: 24, width: 2, height: 2, codec: "avc1.640028", mimeType: "video/mp4", encodedFrameCount: 2, hashes: ["a", "b"] }]
	: [true, { png: btoa("png") }]);
const made = await appVideo({ document: "{}", startFrame: 0, endFrame: 1, fps: 24, width: 2, height: 2 });
assert.equal(made.blob.type, "video/mp4");
assert.equal(new TextDecoder().decode(await made.blob.arrayBuffer()), "abc");
assert.deepEqual([made.frameCount, made.encodedFrameCount, made.hashes.length, made.codec], [2, 2, 2, "avc1.640028"]);
assert.ok(!("mp4" in made) && made.drawnBy.renderer.backend === "Metal");
assert.equal(await appStillPng({ document: "{}", request: {} }), `data:image/png;base64,${btoa("png")}`);
window.__COZYCLAY_APP__ = { nativeVideo: false };
const previous = asked.length;
assert.equal(await appVideo({ document: "{}", startFrame: 0, endFrame: 1, fps: 24, width: 2, height: 2 }), null);
assert.equal(asked.length, previous, "a shell without native video goes straight to the page encoder");
assert.equal(await appStillPng({ document: "{}", request: {} }), `data:image/png;base64,${btoa("png")}`);
console.log("app pictures checks PASS");
