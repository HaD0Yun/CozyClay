import assert from "node:assert/strict";
import { readdirSync, readFileSync } from "node:fs";
import * as THREE from "three";
import config from "../scene/vite.config.js";
import scene from "../scene/content.js";
import preview from "./fixtures/editor-scene.mjs";

assert.equal(config.publicDir, false, "standalone build copies only listed public resources");
assert.equal(config.build.outDir, "dist/scene-node");
assert.equal(config.define["import.meta.env.VITE_THREE_NODE"], '"1"');
// Usage events leave through the editor's own small client: the analytics SDK and its recorder are not in the build.
const assets = new URL("../dist/scene-node/assets/", import.meta.url);
const scripts = readdirSync(assets).filter(name => name.endsWith(".js"));
assert.ok(scripts.some(name => name.startsWith("telemetry-client-")));
for (const name of scripts) assert.doesNotMatch(readFileSync(new URL(name, assets), "utf8"), /rrweb|__PosthogExtensions__|session_recording:\{/, name);
assert.deepEqual(readdirSync(assets).filter(name => name.endsWith(".map")), [], "no source maps in the package");
const source = new URL("../scene/content.js", import.meta.url);
assert.equal(readFileSync(new URL("../dist/scene-node/scene/content.js", import.meta.url), "utf8"), readFileSync(source, "utf8"));
const stage = scene({ THREE, renderer: {} });
const sample = preview({ THREE, label: name => name });
for (const key of ["title", "frames", "fps", "poster", "cuts"]) {
	assert.deepEqual(sample[key], stage[key], "software rendering fixture uses the production " + key);
}
assert.ok(stage.scene.isScene && stage.camera.isPerspectiveCamera);
assert.ok(stage.frames > 0 && stage.fps > 0);
assert.equal(stage.cuts[0].start, 0);
for (const { start } of stage.cuts) {
	assert.ok(start < stage.frames);
	stage.frame(start);
	stage.cameraFrame(start);
	assert.ok(stage.camera.position.toArray().every(Number.isFinite));
}
console.log("PASS standalone scene and editable default source");
