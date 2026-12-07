#!/usr/bin/env node
// The channel in event frames (src/kernel/kernel-link.js form B, the agent sidecar's own form) end to end, over a
// real live hub (mcp/live-hub.mjs) and a real Studio page. This script plays the sidecar's side as
// bin/agent/box-kernel-session.mjs writes it: one native session (`cozykernel serve`) started as a new box project;
// kernel.document when the page says kernel.hello, kernel.delta after every change, the page's kernel.patch applied
// and answered with kernel.patched or kernel.refused + kernel.document. After each step the page's stores are
// compared with the owner's document read again from the binary.
//
// Run: `COZYCLAY_LIVE_PORT=5605 npx vite --host 127.0.0.1 --port 5604 --strictPort`, then
//      `STUDIO_URL=http://127.0.0.1:5604/app/ LIVE_PORT=5605 node test/kernel/verify-kernel-hub-events-browser.mjs`
import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { createInterface } from "node:readline";
import { existsSync, writeFileSync } from "node:fs";
import { startLiveHub } from "../../mcp/live-hub.mjs";
import { openBrowser, loadStudio, fixture, waitFor, outFile } from "./browser-harness.mjs";

const LIVE_PORT = Number(process.env.LIVE_PORT ?? 5605);
const OUT = outFile("hub-events.json");
const binary = new URL("../../native/kernel/target/release/cozykernel", import.meta.url);
assert.ok(existsSync(binary), "build the native kernel first");
const child = spawn(binary.pathname, ["serve"], { stdio: ["pipe", "pipe", "inherit"] });
const waiting = [];
createInterface({ input: child.stdout }).on("line", line => waiting.shift()(JSON.parse(line)));
const SESSION = "box-conversation";
const native = (method, params = {}) => new Promise(resolve => { waiting.push(resolve); child.stdin.write(`${JSON.stringify({ method, session: SESSION, params })}\n`); });
const result = async (method, params) => { const r = await native(method, params); if (!r.ok) throw Object.assign(new Error(r.error.message), { code: r.error.code }); return r.result; };

const hub = await startLiveHub(LIVE_PORT);
assert.ok(hub, `the live hub bound ${LIVE_PORT}`);
const heard = [], sent = [];
let workspaceId = null, last = 0, answering = true;
const send = (name, payload) => { sent.push(name); return hub.sendEvent(workspaceId, name, payload); };
const whole = async () => { const { revision, document } = await result("doc"); last = revision; send("kernel.document", { session: SESSION, revision, document }); };
const tell = async () => { const { revision } = await result("revision"); if (revision === last) return; const delta = await result("delta", { since: last }); last = Number.isInteger(delta.to) ? delta.to : revision; send("kernel.delta", { session: SESSION, revision: last, delta }); };
hub.onEvent = async ({ workspaceHandle, name, payload }) => {
	if (!name.startsWith("kernel.")) return;
	heard.push(name);
	workspaceId = hub.workspaceIds.get(workspaceHandle) ?? workspaceId;
	if (!answering) return;
	if (name === "kernel.hello") return whole();
	if (name !== "kernel.patch") return;
	try { const { revision } = await result("patch", { ops: payload.ops, ...(Number.isInteger(payload.base) ? { base: payload.base } : {}) }); await tell(); send("kernel.patched", { session: SESSION, id: payload.id, revision }); }
	catch (error) { send("kernel.refused", { session: SESSION, id: payload.id, error: { code: error.code, message: error.message } }); await whole(); }
};

const b = await openBrowser();
const rows = [];
const pause = ms => b.cdp.evaluate(`new Promise(r => setTimeout(r, ${ms}))`);
const compare = async label => {
	const owner = await result("doc");
	const rowsNow = await b.cdp.evaluate(`(async () => { const { activeScene } = await import("/src/kernel/kernel-doc.js"); const k = window.__cozyclayKernel; return k.compare(k.pageScene(), activeScene(${JSON.stringify(owner.document)})).filter(r => !r.path.startsWith("shotDocument.waypoints")); })()`);
	const mode = await b.cdp.evaluate("window.__cozyclayKernel.bridge.mode");
	rows.push({ label, owner: owner.revision, mode, equal: rowsNow.length === 0, differences: rowsNow.slice(0, 3) });
	console.log(`${rowsNow.length ? "FAIL" : "PASS"} ${label} (owner revision ${owner.revision}, page ${mode})${rowsNow.length ? " " + JSON.stringify(rowsNow.slice(0, 2)).slice(0, 300) : ""}`);
	assert.deepEqual(rowsNow, [], label);
	return owner;
};
const key = (shift = false) => b.cdp.evaluate(`window.dispatchEvent(new KeyboardEvent("keydown", { key: "z", code: "KeyZ", ctrlKey: true, metaKey: true, shiftKey: ${shift}, bubbles: true }))`);
let failed = null;
try {
	// the sidecar's session: a new box project the agent built in, with no page heard yet
	await result("new", { form: "box" });
	await result("eval", { script: "table = box(1.2, 0.74, 0.8, at=(0, 0), color=\"#8a5a3c\")\nbench = box(1.4, 0.45, 0.4, at=(0, 1.2))\nana = person(stand, at=(2, -2), color=blue) | pin(40, (0, 1.2), sit, face=180)\ns1 = shot(0, 120, subjects=[ana], size=wide)" });
	// a page with an empty box project opens: it says hello, the sidecar sends its document, the page follows
	await loadStudio(b.cdp, fixture("07-empty"));
	await waitFor("the page follows the session", () => b.cdp.evaluate(`window.__cozyclayKernel?.bridge.following() === ${JSON.stringify(SESSION)}`), { timeoutMs: 60000 });
	await pause(400);
	await compare("kernel.document: the page shows what the agent built in its own project");
	// the agent goes on
	await result("eval", { script: "lamp = box(0.3, 1.6, 0.3, at=(1.5, 1.5), color=\"#ddcc88\")\nben = person(sit, at=(0.3, 1.2), face=180, color=red)" });
	await tell(); await pause(400);
	await compare("kernel.delta: the agent's change shows in the page");
	// the user's edit in the page reaches the owner as kernel.patch
	const table = await b.cdp.evaluate("window.__cozyclayKernel.pageScene().objects.find(o => o.name === 'table').id");
	assert.equal(await b.cdp.evaluate(`window.__cozyclay.runStudioAction("object.update", { id: ${JSON.stringify(table)}, patch: { x: 1.75, rot: 30 } }, true)?.ok`), true);
	await waitFor("kernel.patched", async () => sent.includes("kernel.patched"), { timeoutMs: 10000 });
	await pause(300);
	const afterEdit = await compare("kernel.patch: the page's edit landed in the owner");
	assert.equal(afterEdit.document.scenes.scenes[0].objects.find(o => o.id === table).x, 1.75);
	// Ctrl+Z: this owner takes no history steps, so the page's own undo steps and goes to the owner as a patch
	const patches = heard.filter(name => name === "kernel.patch").length;
	await key();
	await waitFor("the undo's patch", async () => heard.filter(name => name === "kernel.patch").length > patches, { timeoutMs: 10000 });
	await pause(400);
	const undone = await compare("Ctrl+Z: the page's own undo reached the owner");
	assert.equal(undone.document.scenes.scenes[0].objects.find(o => o.id === table).x, 0);
	// a patch made on a revision the owner has left: refused, the user told, the page put back
	await result("eval", { script: "crate = box(0.5, 0.5, 0.5, at=(-2, -2))" }); // the page is not told yet
	await b.cdp.evaluate(`window.__cozyclay.runStudioAction("object.update", { id: ${JSON.stringify(table)}, patch: { z: -3 } }, true)?.ok`);
	await waitFor("kernel.refused", async () => sent.includes("kernel.refused"), { timeoutMs: 10000 });
	await pause(500);
	const refused = await compare("kernel.refused: the page is put back from the document that follows");
	assert.equal(refused.document.scenes.scenes[0].objects.find(o => o.id === table).z, 0, "the refused edit did not land");
	// a reload of the page: it says hello again and follows again
	await loadStudio(b.cdp, fixture("07-empty"), { keep: true });
	await waitFor("the page follows again after a reload", () => b.cdp.evaluate(`window.__cozyclayKernel?.bridge.following() === ${JSON.stringify(SESSION)}`), { timeoutMs: 60000 });
	await pause(400);
	await compare("a reload: the page says hello and follows the session again");
	// the sidecar ends without a word: the page's next edit is not answered, and the page owns the document again
	answering = false;
	await b.cdp.evaluate(`window.__cozyclay.runStudioAction("object.update", { id: ${JSON.stringify(table)}, patch: { z: 2.5 } }, true)?.ok`);
	await waitFor("the page owns the document again", () => b.cdp.evaluate("window.__cozyclayKernel.bridge.mode === 'owner'"), { timeoutMs: 20000 });
	await pause(300);
	const own = await b.cdp.evaluate(`(async () => { const { activeScene } = await import("/src/kernel/kernel-doc.js"); const k = window.__cozyclayKernel; const scene = activeScene(k.bridge.call("doc").document); return { mode: k.bridge.mode, rows: k.compare(k.pageScene(), scene).filter(r => !r.path.startsWith("shotDocument.waypoints")), z: scene.objects.find(o => o.id === ${JSON.stringify(table)}).z, pageZ: k.pageScene().objects.find(o => o.id === ${JSON.stringify(table)}).z, objects: scene.objects.length }; })()`);
	rows.push({ label: "an owner that stops answering: the page owns the document with the edit", ...own });
	console.log(`${own.mode === "owner" && !own.rows.length && own.z === 2.5 && own.pageZ === 2.5 ? "PASS" : "FAIL"} an owner that stops answering: page mode ${own.mode}, the edit kept (z ${own.pageZ}) and in the page's own kernel (z ${own.z}), ${own.objects} objects`);
	assert.equal(own.mode, "owner"); assert.deepEqual(own.rows, []); assert.equal(own.z, 2.5); assert.equal(own.pageZ, 2.5);
} catch (error) { failed = error; console.error(error); }
finally {
	writeFileSync(OUT, JSON.stringify({ rows, heard, sent, failed: failed ? String(failed.stack ?? failed) : null }, null, 2));
	await b.close();
	child.stdin.end();
	await hub.close?.();
	hub.server?.close?.();
}
process.exit(failed ? 1 : 0);
