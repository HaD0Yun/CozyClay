#!/usr/bin/env node
// The page as a follower of a native kernel session (CONTRACT.md 2): `cozykernel serve` plays the agent sidecar's
// session, src/kernel/scene-kernel.js runs as in the page over an in-memory page (the stores' read and show), and the
// link is the Session API over the binary's stdin. Checked after every step: the page's scene equals the owner's
// document (read again from the binary). Steps: an agent works with no page open and the page attaches later (catch
// up), deltas pushed while the page follows, a pushed delta that skips revisions, the page's own edits as patches, a
// patch made on a stale revision (refused, the page put back), undo and redo asked of the owner, and the owner
// handing the document back (the page's WASM kernel owns it after).
// Needs: cargo build --release -p cc-cli (native/kernel).
import assert from "node:assert/strict";
import { kernelBinary } from "../../bin/agent/kernel-process.mjs";
import { spawn } from "node:child_process";
import { createInterface } from "node:readline";
import { readFileSync } from "node:fs";
import { createSceneKernel } from "../../src/kernel/scene-kernel.js";
import { activeScene, sceneDifferences } from "../../src/kernel/kernel-doc.js";

const root = new URL("../../native/kernel/", import.meta.url);
const binary = kernelBinary();
assert.ok(binary, "build the native kernel first: cargo build --release -p cc-cli");
const fixture = name => JSON.parse(readFileSync(new URL(`fixtures/${name}.cclayproject`, root), "utf8"));

// ---- the sidecar's session: the native binary ----
const child = spawn(binary, ["serve"], { stdio: ["pipe", "pipe", "inherit"] });
const lines = createInterface({ input: child.stdout });
const waiting = [];
lines.on("line", line => waiting.shift()(JSON.parse(line)));
let sequence = 0;
const native = (method, params = {}, session = "agent") => new Promise(resolve => { waiting.push(resolve); child.stdin.write(`${JSON.stringify({ id: ++sequence, method, session, params })}\n`); });
const result = async (method, params, session) => { const r = await native(method, params, session); if (!r.ok) throw Object.assign(new Error(r.error.message), { code: r.error.code }); return r.result; };
const link = { session: "agent", request: (method, params) => result(method, params, link.session) };

// ---- the page: its scene as the stores hold it ----
const page = {
	scene: null, name: "Untitled", notes: [], shown: 0, block: null,
	read() { const self = this; return { key: self.scene?.id ?? "none", scene: self.scene, name: self.name, get document() { return { app: "cozyclay", kind: "project", version: 5, name: self.name, form: "box", scenes: { version: 5, activeSceneId: self.scene.id, scenes: [self.scene] } }; } }; },
	apply(scene) { this.scene = JSON.parse(JSON.stringify(scene)); this.shown++; },
	composing: () => false,
	notify(message) { this.notes.push(message); },
	carry(block) { this.block = block; },
};
const flush = () => new Promise(resolve => setTimeout(resolve, 30));
const ignore = row => !row.path.startsWith("shotDocument.waypoints");
async function equalToOwner(label) {
	const owner = await result("doc");
	const rows = sceneDifferences(page.scene, activeScene(owner.document)).filter(ignore);
	assert.deepEqual(rows, [], `${label}: the page shows the owner's document`);
	console.log(`PASS ${label} (owner revision ${owner.revision}, page at ${bridge.revision})`);
	return owner;
}

const bridge = createSceneKernel({ page, link, session: "page-follow" });
try {
	// an agent works with no page open
	await result("open", { document: fixture("07-empty") });
	await result("eval", { script: "table = box(1.2, 0.74, 0.8, at=(0, 0))\nbench = box(1.4, 0.45, 0.4, at=(0, 1.2))" });
	await result("eval", { script: "ana = person(stand, at=(2, -2)) | pin(40, (0, 1.2), sit, face=180)\ns1 = shot(0, 120, subjects=[ana], size=wide)" });
	// the page opens later: it attaches at the owner's revision and shows its document
	const now = await result("doc");
	page.scene = activeScene(fixture("07-empty")); // what the page had before (an empty scene)
	await bridge.attach({ session: "agent", revision: now.revision, document: now.document });
	assert.equal(bridge.mode, "follower");
	await equalToOwner("attach: the page shows what the agent built with no page open");
	// the agent goes on; each change is pushed as the delta since the page's revision
	let at = bridge.revision;
	await result("eval", { script: "lamp = box(0.3, 1.6, 0.3, at=(1.5, 1.5), color=\"#ddcc88\")" });
	await bridge.receive(await result("delta", { since: at }));
	await equalToOwner("a pushed delta");
	// two changes, and the page is pushed only the second: the gap is filled by asking for the delta since its revision
	await result("eval", { script: "table = box(1.2, 0.74, 0.8, at=(0.5, 0))" });
	const middle = (await result("doc")).revision;
	await result("eval", { script: "del(lamp)" });
	await bridge.receive(await result("delta", { since: middle }));
	await equalToOwner("a delta that skips a revision");
	// the page's own edit goes to the owner as a patch on the revision it shows
	at = (await result("doc")).revision;
	page.scene.objects[0] = { ...page.scene.objects[0], x: 2, rot: 45 };
	bridge.settled(); await flush(); await flush();
	const afterEdit = await equalToOwner("the page's edit lands in the owner");
	assert.ok(afterEdit.revision > at);
	assert.equal(activeScene(afterEdit.document).objects[0].x, 2);
	// a stale edit: the owner moved on before the page's patch arrived; it is refused and the page shows the owner's document
	const stale = bridge.revision;
	await result("eval", { script: "crate = box(0.5, 0.5, 0.5, at=(-2, -2))" });
	page.scene.objects[0] = { ...page.scene.objects[0], x: -3 };
	bridge.settled(); await flush(); await flush(); await flush();
	assert.ok(page.notes.at(-1)?.includes("revision"), `the refusal is told to the user: ${page.notes.at(-1)}`);
	const owner = await equalToOwner("a patch on a stale revision is refused and the page put back");
	assert.ok(bridge.revision > stale);
	assert.equal(activeScene(owner.document).objects[0].x, 2, "the refused edit did not land");
	// undo and redo are the owner's
	const undone = await bridge.undo();
	assert.equal(undone.status, "undone");
	await equalToOwner("undo asked of the owner");
	await bridge.redo();
	await equalToOwner("redo asked of the owner");
	// the sidecar ends and hands the document back: the page's WASM kernel owns it
	const last = await result("doc");
	await bridge.release({ document: last.document });
	assert.equal(bridge.mode, "owner");
	assert.deepEqual(sceneDifferences(page.scene, activeScene(bridge.call("doc").document)).filter(ignore), []);
	page.scene.objects[0] = { ...page.scene.objects[0], z: 3 };
	bridge.settled(); await flush();
	assert.deepEqual(sceneDifferences(page.scene, activeScene(bridge.call("doc").document)).filter(ignore), []);
	assert.equal(activeScene(bridge.call("doc").document).objects[0].z, 3);
	console.log("PASS released: the page's own kernel owns the document and takes the next edit");
} finally {
	child.stdin.end();
	bridge.close();
}
