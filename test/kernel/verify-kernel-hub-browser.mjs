#!/usr/bin/env node
// The channel of src/kernel/kernel-link.js end to end, over a real live hub (mcp/live-hub.mjs) and a real Studio page:
// this script plays the agent sidecar. It owns a native session (`cozykernel serve`), works on it before any page is
// open, then a box project's page connects; on the page's kernel.hello it sends kernel_attach, pushes kernel_delta
// after each agent change, answers the page's kernel.request events (patches of the page's edits, undo) with
// kernel_answer, and at the end hands the document back with kernel_detach. After each step the page's stores are
// compared with the owner's document read again from the binary.
//
// Run: `COZYCLAY_LIVE_PORT=5605 npx vite --host 127.0.0.1 --port 5604 --strictPort` (a page whose hub is this script's),
//      then `STUDIO_URL=http://127.0.0.1:5604/app/ LIVE_PORT=5605 node test/kernel/verify-kernel-hub-browser.mjs`
import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { createInterface } from "node:readline";
import { existsSync, writeFileSync } from "node:fs";
import { startLiveHub } from "../../mcp/live-hub.mjs";
import { openBrowser, loadStudio, fixture, waitFor } from "./browser-harness.mjs";

const LIVE_PORT = Number(process.env.LIVE_PORT ?? 5605);
const OUT = process.env.OUT ?? "notes-ui/hub-follower.json";
const binary = new URL("../../native/kernel/target/release/cozykernel", import.meta.url);
assert.ok(existsSync(binary), "build the native kernel first");
const child = spawn(binary.pathname, ["serve"], { stdio: ["pipe", "pipe", "inherit"] });
const waiting = [];
createInterface({ input: child.stdout }).on("line", line => waiting.shift()(JSON.parse(line)));
const native = (method, params = {}, session = "agent") => new Promise(resolve => { waiting.push(resolve); child.stdin.write(`${JSON.stringify({ method, session, params })}\n`); });
const result = async (method, params) => { const r = await native(method, params); if (!r.ok) throw new Error(`${r.error.code}: ${r.error.message}`); return r.result; };

const hub = await startLiveHub(LIVE_PORT);
assert.ok(hub, `the live hub bound ${LIVE_PORT}`);
const log = [], hellos = [];
let handle = null;
hub.onEvent = async ({ workspaceHandle, name, payload }) => {
	if (name === "kernel.hello") { hellos.push({ workspaceHandle, payload }); return; }
	if (name !== "kernel.request") return;
	const response = await native(payload.method, payload.params ?? {}, payload.session);
	log.push({ method: payload.method, ok: response.ok, code: response.error?.code });
	await hub.command("kernel_answer", { requestId: payload.requestId, response }, workspaceHandle);
	// every change the owner took is pushed to the page, as a sidecar does after its own evals
	if (response.ok && ["patch", "tx"].includes(payload.method)) await push(workspaceHandle);
};
let pushedAt = null;
async function push(to = handle) {
	const delta = await result("delta", { since: pushedAt });
	pushedAt = delta.to ?? pushedAt;
	return hub.command("kernel_delta", { session: "agent", delta }, to);
}

const b = await openBrowser();
const rows = [];
const compare = async label => {
	const owner = await result("doc");
	const rowsNow = await b.cdp.evaluate(`(async () => { const { activeScene } = await import("/src/kernel/kernel-doc.js"); const k = window.__cozyclayKernel; return k.compare(k.pageScene(), activeScene(${JSON.stringify(owner.document)})).filter(r => !r.path.startsWith("shotDocument.waypoints")); })()`);
	const mode = await b.cdp.evaluate("window.__cozyclayKernel.bridge.mode");
	rows.push({ label, owner: owner.revision, mode, equal: rowsNow.length === 0, differences: rowsNow.slice(0, 3) });
	console.log(`${rowsNow.length ? "FAIL" : "PASS"} ${label} (owner revision ${owner.revision}, page ${mode})${rowsNow.length ? " " + JSON.stringify(rowsNow.slice(0, 2)) : ""}`);
	assert.deepEqual(rowsNow, [], label);
};
let failed = null;
try {
	// the agent works before any page is open
	const empty = fixture("07-empty");
	await result("open", { document: empty });
	await result("eval", { script: "table = box(1.2, 0.74, 0.8, at=(0, 0), color=\"#8a5a3c\")\nbench = box(1.4, 0.45, 0.4, at=(0, 1.2))\nana = person(stand, at=(2, -2), color=blue) | pin(40, (0, 1.2), sit, face=180)\ns1 = shot(0, 120, subjects=[ana], size=wide)" });
	// the page of the same project opens later; it says hello, the sidecar attaches it
	await loadStudio(b.cdp, empty);
	handle = await waitFor("the page's hello", async () => hellos.at(-1)?.workspaceHandle, { timeoutMs: 60000 });
	const now = await result("doc");
	pushedAt = now.revision;
	const attached = await hub.command("kernel_attach", { session: "agent", revision: now.revision, document: now.document }, handle);
	assert.equal(attached.following, true);
	await b.cdp.evaluate("new Promise(r => setTimeout(r, 300))");
	await compare("attach: the page shows what the agent made with no page open");
	// the page carries the kernel block through its save (CONTRACT.md 5, 17.9): the autosaved scene holds the owner's names
	await b.cdp.evaluate("new Promise(r => setTimeout(r, 900))");
	const carried = await b.cdp.evaluate(`(() => { const saved = JSON.parse(localStorage.getItem("cozyclay.scenes.v5")); const stage = saved.scenes.find(s => s.id === saved.activeSceneId)?.stage ?? saved.scenes[0].stage; return stage.kernel?.names?.map(n => n.name) ?? null; })()`);
	const names = now.document.scenes.scenes[0].stage.kernel.names.map(n => n.name);
	assert.deepEqual(carried, names, "the autosaved scene carries the kernel block");
	rows.push({ label: "the autosave carries the kernel block", names: carried });
	console.log(`PASS the autosaved scene carries the kernel block (names ${carried.join(", ")})`);
	// the agent goes on while the page is open
	await result("eval", { script: "lamp = box(0.3, 1.6, 0.3, at=(1.5, 1.5), color=\"#ddcc88\")\nben = person(sit, at=(0.3, 1.2), face=180, color=red)" });
	await push();
	await b.cdp.evaluate("new Promise(r => setTimeout(r, 300))");
	await compare("a pushed delta: the agent's change shows in the page");
	// the user's edit in the page reaches the owner as a patch
	const table = await b.cdp.evaluate("window.__cozyclayKernel.pageScene().objects.find(o => o.name === 'table').id");
	const moved = await b.cdp.evaluate(`window.__cozyclay.runStudioAction("object.update", { id: ${JSON.stringify(table)}, patch: { x: 1.75, rot: 30 } }, true)?.ok`);
	assert.equal(moved, true);
	await waitFor("the owner took the page's patch", async () => log.some(row => row.method === "patch" && row.ok), { timeoutMs: 10000 });
	await b.cdp.evaluate("new Promise(r => setTimeout(r, 300))");
	await compare("the page's edit landed in the owner");
	const ownerTable = (await result("doc")).document.scenes.scenes[0].objects.find(o => o.id === table);
	assert.equal(ownerTable.x, 1.75);
	// Ctrl+Z asks the owner
	await b.cdp.evaluate(`window.dispatchEvent(new KeyboardEvent("keydown", { key: "z", code: "KeyZ", ctrlKey: true, metaKey: true, bubbles: true }))`);
	await waitFor("the owner undid", async () => log.some(row => row.method === "tx" && row.ok), { timeoutMs: 10000 });
	await b.cdp.evaluate("new Promise(r => setTimeout(r, 400))");
	await compare("Ctrl+Z: the owner's undo, shown in the page");
	assert.equal((await result("doc")).document.scenes.scenes[0].objects.find(o => o.id === table).x, 0);
	// the sidecar ends: the page owns the document again (its WASM kernel) and keeps editing
	const last = await result("doc");
	const released = await hub.command("kernel_detach", { session: "agent", document: last.document }, handle);
	assert.equal(released.owner, true);
	await b.cdp.evaluate(`window.__cozyclay.runStudioAction("object.update", { id: ${JSON.stringify(table)}, patch: { z: 2.5 } }, true)`);
	await b.cdp.evaluate("new Promise(r => setTimeout(r, 300))");
	const own = await b.cdp.evaluate(`(async () => { const { activeScene } = await import("/src/kernel/kernel-doc.js"); const k = window.__cozyclayKernel; return { mode: k.bridge.mode, rows: k.compare(k.pageScene(), activeScene(k.bridge.call("doc").document)).filter(r => !r.path.startsWith("shotDocument.waypoints")), z: activeScene(k.bridge.call("doc").document).objects.find(o => o.id === ${JSON.stringify(table)}).z }; })()`);
	rows.push({ label: "detach: the page's kernel owns it and takes the next edit", ...own });
	console.log(`${own.mode === "owner" && !own.rows.length && own.z === 2.5 ? "PASS" : "FAIL"} detach: page mode ${own.mode}, the next edit in the page's own kernel (z ${own.z})`);
	assert.equal(own.mode, "owner"); assert.deepEqual(own.rows, []); assert.equal(own.z, 2.5);
} catch (error) { failed = error; console.error(error); }
finally {
	writeFileSync(OUT, JSON.stringify({ rows, requests: log, failed: failed ? String(failed.stack ?? failed) : null }, null, 2));
	await b.close();
	child.stdin.end();
	await hub.close?.();
	hub.server?.close?.();
}
process.exit(failed ? 1 : 0);
