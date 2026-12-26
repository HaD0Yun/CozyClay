#!/usr/bin/env node
import assert from "node:assert/strict";
import { createServer } from "node:http";
import { mkdtempSync, appendFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { openSceneHost } from "../bin/scene/host.mjs";
import { readScene } from "../bin/scene/file.mjs";

const temp = mkdtempSync(join(tmpdir(), "cozyclay-receipt-"));
const file = join(temp, "content.js");
const host = openSceneHost();
let queries = 0;
const server = createServer(async (req, res) => {
	if (req.url !== "/scene/query") return res.writeHead(404).end();
	queries++;
	let body = "";
	for await (const chunk of req) body += chunk;
	const request = JSON.parse(body), current = readScene(file);
	assert.equal(request.revision, current.revision, "query keeps source revision checks");
	res.writeHead(200, { "Content-Type": "application/json" });
	res.end(JSON.stringify({ connected: true, revision: current.revision, stateRevision: 7,
		active: true, title: "Receipt test", sceneId: "source-main", frame: 0, frames: 240, fps: 24,
		selected: "", shotAspect: "16:9", objects: [], characters: [], cuts: [] }));
});

try {
	host.ensureScene(file);
	await new Promise(resolve => server.listen(0, "127.0.0.1", resolve));
	const port = server.address().port, run = host.openTools(), options = { file, port };
	const first = await run(options, "scene_status", {});
	assert.equal(first.fromReceipt, undefined);
	assert.match(first.receipt, /^[0-9a-f-]{36}$/);
	assert.equal(queries, 1);
	const duplicate = await run(options, "scene_status", {});
	assert.equal(duplicate.fromReceipt, undefined);
	assert.equal(queries, 2, "plain status remains a fresh editor round trip");
	const cached = await run(options, "scene_status", { receipt: first.receipt });
	assert.equal(cached.fromReceipt, true);
	assert.equal(cached.receipt, first.receipt);
	assert.equal(queries, 2, "read-your-write status receipt avoids the duplicate round trip");

	const edited = await run(options, "scene_edit", { revision: first.revision, find: '"Cube"', replace: '"Box"' });
	assert.match(edited.receipt, /^[0-9a-f-]{36}$/);
	assert.equal(queries, 3, "edit performs one preview query");
	const editCached = await run(options, "scene_status", { receipt: edited.receipt });
	assert.equal(editCached.fromReceipt, true);
	assert.equal(editCached.revision, edited.revision);
	assert.equal(queries, 3, "edit receipt reads back locally");
	await run(options, "scene_status", {});
	assert.equal(queries, 4, "plain status pays one fresh editor round trip");

	appendFileSync(file, "\n// changed outside the receipt\n");
	await assert.rejects(run(options, "scene_status", { receipt: edited.receipt }), /Stale scene receipt/);
	assert.equal(queries, 4, "stale receipt fails before a hidden refresh");
	console.log("PASS read-your-write receipts avoid duplicate status fetches (0 extra queries vs 1 plain refresh) and reject stale source revisions");
} finally {
	server.close();
	host.dispose();
	rmSync(temp, { recursive: true, force: true });
}
