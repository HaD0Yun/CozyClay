#!/usr/bin/env node
import assert from "node:assert/strict";
import { sourceDigest } from "../src/project-source.js";
import { loadSceneSource, readSceneSource } from "../src/scene-node/source-loader.js";

const code = "export default () => ({ scene: { isScene: true }, frames: 24 });\n";
const revision = await sourceDigest(code);
const calls = [];
const fetchImpl = async url => {
	calls.push(String(url));
	return { ok: true, status: 200, arrayBuffer: async () => new TextEncoder().encode(code).buffer };
};

const imported = [];
const loaded = await loadSceneSource("http://scene.test/content.js?revision=" + revision, revision, {
	fetchImpl,
	importSource: async (text, sourceRevision) => {
		imported.push({ text, sourceRevision });
		return "factory";
	},
});
assert.deepEqual(calls, ["http://scene.test/content.js?revision=" + revision], "one request supplies verification and evaluation");
assert.deepEqual(imported, [{ text: code, sourceRevision: revision }], "the importer receives the verified bytes");
assert.equal(loaded.factory, "factory");
assert.equal(loaded.sha256, revision);

await assert.rejects(
	() => readSceneSource("http://scene.test/content.js?revision=bad", "0".repeat(64), fetchImpl),
	/Scene changed during load/,
);

await assert.rejects(
	() => loadSceneSource("http://scene.test/content.js", revision, { fetchImpl }),
	/loadSceneSource needs an importSource function/,
);

console.log("PASS scene source is fetched once, verified, then evaluated");
