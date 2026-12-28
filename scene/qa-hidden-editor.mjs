// node tools/run-qa.mjs --scene scene/qa-hidden-editor.mjs
// An agent's editor may be a page nobody looks at: a browser tab behind another, or a desktop view that is out of sight.
// Such a page gets no animation frames and no ResizeObserver calls. It still loads the scene, takes edits and draws.
import assert from "node:assert/strict";
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { openSceneHost } from "../bin/scene/host.mjs";
import { serveScene } from "../bin/scene/serve.mjs";
import { cameraBrowser } from "../test/camera-browser-harness.mjs";

const folder = mkdtempSync(join(tmpdir(), "qa-hidden-")), file = join(folder, "content.js"), host = openSceneHost();
const b = await cameraBrowser();
let server;
try {
	const { targetId } = await b.send("Target.createTarget", { url: "about:blank" });
	await b.send("Target.activateTarget", { targetId });
	host.ensureScene(file);
	server = await serveScene({ port: 0, file });
	const { port } = server.address(), run = host.openTools(), tool = (name, args) => run({ file, port }, "scene_" + name, args);
	await b.navigate(`http://127.0.0.1:${port}/scene/`);
	assert.equal(await b.evaluate("document.visibilityState"), "hidden", "the page is out of sight");

	const first = await tool("capture", { frame: 0 });
	assert.ok(first.image?.length > 1000, "the scene is drawn: " + first.error);
	const { revision } = await tool("read", {});
	const saved = await tool("edit", { revision, edits: [["scene.add(shape", "shape.position.x = 2; scene.add(shape"]] });
	assert.equal(saved.preview.error, undefined);
	assert.notEqual((await tool("capture", { frame: 0 })).image, first.image, "and an edit is drawn");
	assert.equal((await tool("status", { frames: [0, 100], inspect: ["Cube"] })).measurements.length, 2, "and measured");
	assert.equal(await b.evaluate("document.visibilityState"), "hidden");
	console.log("PASS an editor out of sight loads, takes edits and draws");
} finally {
	b.close();
	server?.close();
	server?.closeAllConnections();
	host.dispose();
	rmSync(folder, { recursive: true, force: true });
}
