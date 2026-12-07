#!/usr/bin/env node
// A box project in the real Studio page (headless Chrome): every edit a user makes goes through the page's own action
// entry (window.__cozyclay.runStudioAction: the bus run with origin "ui" that the panels, the outliner, the timeline and
// the gizmo call) or the keyboard (Ctrl+Z, Ctrl+Shift+Z); after each, the page's stores and the kernel's document are
// read and compared record by record and field by field, and the kernel's document is read again from the kernel
// itself (`doc`), not from the page's copy. Then the page is reloaded and the scene, its undo history and a named
// checkpoint are found again. Writes a JSON record to OUT (default: a folder under the system's temporary folder).
//
// Run: `COZYCLAY_LIVE_PORT=5602 node tools/dev-full.mjs --host 127.0.0.1 --port 5601` in one shell, then
//      `node test/kernel/verify-kernel-studio-browser.mjs`
import assert from "node:assert/strict";
import { writeFileSync } from "node:fs";
import { openBrowser, loadStudio, fixture, waitFor, outFile } from "./browser-harness.mjs";

const OUT = outFile("studio-edits.json");
const FIXTURE = process.env.FIXTURE ?? "01-sit-walk";
const b = await openBrowser();
const rows = [];
const run = (id, args) => b.cdp.evaluate(`(async () => { const r = await window.__cozyclay.runStudioAction(${JSON.stringify(id)}, ${JSON.stringify(args)}, true); return r && { ok: r.ok, code: r.code, message: r.message, output: r.output }; })()`);
const settle = () => b.cdp.evaluate("new Promise(r => setTimeout(r, 120))");
/** Page stores against the page's copy, and against the kernel's own `doc`. */
const compare = () => b.cdp.evaluate(`(async () => {
	const k = window.__cozyclayKernel, { activeScene } = await import("/src/kernel/kernel-doc.js");
	const own = k.bridge.mode === "owner" ? k.bridge.call("doc").document : k.bridge.document();
	const ignore = row => !row.path.startsWith("shotDocument.waypoints");
	return { revision: k.bridge.revision, copy: k.equal(), own: k.compare(k.pageScene(), activeScene(own)).filter(ignore), counts: { objects: k.pageScene().objects.length, people: k.pageScene().stage.characters.length, shots: k.pageScene().shotDocument?.shots?.length ?? 0, frames: k.pageScene().shotDocument?.frameCount } };
})()`);
async function step(label, how, act, expect = () => {}) {
	const before = await compare();
	const answer = await act();
	await settle();
	const after = await compare();
	const row = { label, how, answer: answer && { ok: answer.ok, code: answer.code, message: answer.message?.slice?.(0, 160) }, revision: [before.revision, after.revision], equalCopy: after.copy.length === 0, equalKernel: after.own.length === 0, counts: after.counts, differences: after.own.slice(0, 4) };
	rows.push(row);
	console.log(`${row.equalCopy && row.equalKernel ? "PASS" : "FAIL"} ${label}: revision ${before.revision} -> ${after.revision}${after.own.length ? ` differences ${JSON.stringify(after.own.slice(0, 2))}` : ""}`);
	expect(before, after, answer);
	return after;
}
const key = (code, shift = false) => b.cdp.evaluate(`(() => { const init = { key: ${JSON.stringify(code)}, code: "Key" + ${JSON.stringify(code.toUpperCase())}, ctrlKey: true, metaKey: navigator.platform.includes("Mac"), shiftKey: ${shift}, bubbles: true }; window.dispatchEvent(new KeyboardEvent("keydown", init)); return true; })()`);

let failed = null;
try {
	const project = fixture(FIXTURE);
	await loadStudio(b.cdp, project);
	await waitFor("kernel owner", () => b.cdp.evaluate("window.__cozyclayKernel?.bridge.mode === 'owner'"), { timeoutMs: 60000 });
	const start = await compare();
	assert.deepEqual(start.own, [], "the page opens the box project in the kernel as it shows it");
	const ids = await b.cdp.evaluate(`(() => { const s = window.__cozyclayKernel.pageScene(); return { objects: s.objects.map(o => o.id), people: s.stage.characters.map(c => c.id), shots: (s.shotDocument?.shots ?? []).map(x => ({ id: x.id, start: x.startFrame, end: x.endFrame, keys: x.cameraKeys.map(k => ({ id: k.id, frame: k.frame })) })) }; })()`);
	const grow = (label) => (before, after) => assert.ok(after.revision > before.revision, `${label} moved the kernel's revision`);
	const [o1, o2] = ids.objects, [p1] = ids.people, s1 = ids.shots[0];
	await step("object move", "object.update", () => run("object.update", { id: o1, patch: { x: 1.25, z: -0.5 } }), grow("move"));
	await step("object turn", "object.update", () => run("object.update", { id: o1, patch: { rot: 35 } }), grow("turn"));
	await step("object scale", "object.update", () => run("object.update", { id: o1, patch: { scaleX: 1.5, scaleY: 0.8 } }), grow("scale"));
	await step("object rename", "object.rename", () => run("object.rename", { id: o1, name: "renamed table" }), grow("rename"));
	await step("object recolour", "object.update", () => run("object.update", { id: o1, patch: { color: "#aa3344" } }), grow("recolour"));
	await step("object add", "object.sculpt", () => run("object.sculpt", { name: "crate", recipe: { version: 1, parts: [{ id: "b1", shape: "box", size: [0.6, 0.4, 0.6], position: [0, 0.2, 0], rotation: [0, 0, 0], color: "#c2c6c8", roundness: 0.1 }] }, placement: { x: 3, y: 0, z: 2, rot: 0 } }), (before, after) => assert.equal(after.counts.objects, before.counts.objects + 1));
	await step("object delete", "object.remove", () => run("object.remove", { ids: [o2] }), (before, after) => assert.equal(after.counts.objects, before.counts.objects - 1));
	await step("person move", "character.move", () => run("character.move", { characterId: p1, x: 1.5, z: -3.5, rot: 20 }), grow("person move"));
	await step("person posture", "character.update", () => run("character.update", { characterId: p1, patch: { posture: "sit" } }), grow("posture"));
	await step("person posture back", "character.update", () => run("character.update", { characterId: p1, patch: { posture: "stand" } }), grow("posture back"));
	await step("pin add", "character.addWaypoint", () => run("character.addWaypoint", { characterId: p1, position: { x: 2, z: -1 }, frame: 200 }), grow("pin add"));
	await step("pin move", "character.moveWaypoint", () => run("character.moveWaypoint", { characterId: p1, frame: 200, position: { x: 2.5, z: -0.5 } }), grow("pin move"));
	await step("pin delete", "character.removeWaypoint", () => run("character.removeWaypoint", { characterId: p1, frame: 200 }), grow("pin delete"));
	if (s1) {
		await step("camera key add", "shot.addKey", () => run("shot.addKey", { shotId: s1.id, frame: Math.min(s1.end, s1.start + 40) }), grow("key add"));
		const keys = await b.cdp.evaluate(`window.__cozyclayKernel.pageScene().shotDocument.shots.find(x => x.id === ${JSON.stringify(s1.id)}).cameraKeys.map(k => ({ id: k.id, frame: k.frame }))`);
		const added = keys.find(k => !s1.keys.some(old => old.id === k.id));
		if (added) {
			await step("camera key move", "shot.moveKey", () => run("shot.moveKey", { shotId: s1.id, keyId: added.id, frame: Math.min(s1.end, added.frame + 10) }), grow("key move"));
			await step("camera key ease", "shot.setKeyEase", () => run("shot.setKeyEase", { shotId: s1.id, keyId: added.id, ease: "linear" }), grow("key ease"));
			await step("camera key delete", "shot.removeKey", () => run("shot.removeKey", { shotId: s1.id, keyId: added.id }), grow("key delete"));
		}
		await step("shot rename", "shot.rename", () => run("shot.rename", { shotId: s1.id, name: "opening" }), grow("shot rename"));
		await step("shot range", "shot.setRange", () => run("shot.setRange", { shotId: s1.id, range: { startFrame: s1.start, endFrameExclusive: s1.end - 10 } }), grow("shot range"));
	}
	await step("timeline length", "shot.setTimeline", () => run("shot.setTimeline", { frameCount: 480 }), (before, after) => assert.equal(after.counts.frames, 480));
	await step("shot add", "shot.create", () => run("shot.create", {}), (before, after) => assert.equal(after.counts.shots, before.counts.shots + 1));
	const lastShot = await b.cdp.evaluate("window.__cozyclayKernel.pageScene().shotDocument.shots.at(-1).id");
	await step("shot delete", "shot.remove", () => run("shot.remove", { shotId: lastShot }), (before, after) => assert.equal(after.counts.shots, before.counts.shots - 1));
	// the keyboard's undo and redo step the page's own history, as on the base, and the kernel takes the same step of its own
	const undoKey = async () => { await key("z"); await b.cdp.evaluate("new Promise(r => setTimeout(r, 200))"); };
	const redoKey = async () => { await key("z", true); await b.cdp.evaluate("new Promise(r => setTimeout(r, 200))"); };
	const history = () => b.cdp.evaluate("(() => { const l = window.__cozyclayKernel.bridge.list(); return { undo: l.undo, redo: l.redo }; })()");
	let h0 = await history();
	await step("undo (Ctrl+Z)", "keyboard", undoKey, (before, after) => assert.equal(after.counts.shots, before.counts.shots + 1, "undo brings the deleted shot back"));
	let h1 = await history();
	assert.deepEqual(h1, { undo: h0.undo - 1, redo: h0.redo + 1 }, "the kernel took the page's undo as an undo of its own history, not as a new edit");
	await step("undo again (Ctrl+Z)", "keyboard", undoKey);
	await step("redo (Ctrl+Shift+Z)", "keyboard", redoKey);
	assert.deepEqual(await history(), h1, "undo then redo: the kernel's history is where it was");
	// a person added and removed, and both undone
	await step("person add", "character.add", () => run("character.add", { character: { model: "proxy-figure", name: "extra", x: -2, z: 2.5, posture: "stand" } }), (before, after) => assert.equal(after.counts.people, before.counts.people + 1));
	const extra = await b.cdp.evaluate("window.__cozyclayKernel.pageScene().stage.characters.at(-1).id");
	await step("person delete", "character.remove", () => run("character.remove", { characterId: extra }), (before, after) => assert.equal(after.counts.people, before.counts.people - 1));
	await step("undo the delete (Ctrl+Z)", "keyboard", undoKey, (before, after) => assert.equal(after.counts.people, before.counts.people + 1, "the removed person is back"));
	await step("undo the add (Ctrl+Z)", "keyboard", undoKey, (before, after) => assert.equal(after.counts.people, before.counts.people - 1));
	await step("redo the add (Ctrl+Shift+Z)", "keyboard", redoKey, (before, after) => assert.equal(after.counts.people, before.counts.people + 1));
	// an edit the kernel's document does not hold (the scene's name, the scenes store's own history) is undone as on the base
	const sceneNow = () => b.cdp.evaluate("(() => { const s = window.__cozyclayKernel.pageScene(); return { id: s.id, name: s.name }; })()");
	const named = await sceneNow();
	h0 = await history();
	await step("scene rename", "scene.rename", () => run("scene.rename", { sceneId: named.id, name: "renamed scene" }));
	assert.equal((await sceneNow()).name, "renamed scene");
	await step("undo the scene rename (Ctrl+Z)", "keyboard", undoKey);
	assert.equal((await sceneNow()).name, named.name, "Ctrl+Z after a scene rename puts the scene's name back");
	assert.deepEqual(await history(), h0, "and leaves the kernel's history where it was");
	await step("object move after the rename", "object.update", () => run("object.update", { id: o1, patch: { z: 1.75 } }), grow("move"));
	const listed = await b.cdp.evaluate("window.__cozyclayKernel.bridge.list()");
	const made = await b.cdp.evaluate("window.__cozyclayKernel.bridge.checkpoint('before reload')");
	await step("object move after checkpoint", "object.update", () => run("object.update", { id: o1, patch: { x: -1 } }), grow("move"));
	// the autosave writes the scenes after 400 ms; wait for it, then reload
	await b.cdp.evaluate("new Promise(r => setTimeout(r, 900))");
	const beforeReload = await b.cdp.evaluate("({ scene: window.__cozyclayKernel.pageScene(), list: window.__cozyclayKernel.bridge.list(), revision: window.__cozyclayKernel.bridge.revision })");
	await loadStudio(b.cdp, project, { keep: true });
	await waitFor("kernel owner after reload", () => b.cdp.evaluate("window.__cozyclayKernel?.bridge.mode === 'owner'"), { timeoutMs: 60000 });
	const afterReload = await b.cdp.evaluate("({ scene: window.__cozyclayKernel.pageScene(), list: window.__cozyclayKernel.bridge.list(), revision: window.__cozyclayKernel.bridge.revision })");
	const reloaded = await compare();
	const sameScene = await b.cdp.evaluate(`window.__cozyclayKernel.compare(${JSON.stringify(beforeReload.scene)}, window.__cozyclayKernel.pageScene()).filter(row => !row.path.startsWith("shotDocument.waypoints"))`);
	console.log(`${sameScene.length === 0 ? "PASS" : "FAIL"} reload: the scene ${sameScene.length ? JSON.stringify(sameScene.slice(0, 3)) : "is the same"}; undo ${beforeReload.list.undo} -> ${afterReload.list.undo}; checkpoints ${JSON.stringify(afterReload.list.checkpoints.map(c => c.name))}; revision ${beforeReload.revision} -> ${afterReload.revision}`);
	assert.deepEqual(sameScene, []);
	assert.equal(afterReload.list.undo, beforeReload.list.undo, "the undo history survives the reload");
	assert.ok(afterReload.list.checkpoints.some(c => c.name === "before reload"), "the named checkpoint survives the reload");
	assert.deepEqual(reloaded.own, []);
	// after the reload the page has no history of its own: the kernel's kept history answers
	h0 = await history();
	await step("undo after reload (Ctrl+Z)", "keyboard", undoKey, (before, after) => assert.ok(after.revision > before.revision));
	assert.deepEqual(await history(), { undo: h0.undo - 1, redo: h0.redo + 1 }, "the kernel's kept history stepped back");
	await step("undo again after reload (Ctrl+Z)", "keyboard", undoKey);
	assert.deepEqual(await history(), { undo: h0.undo - 2, redo: h0.redo + 2 });
	await step("redo after reload (Ctrl+Shift+Z)", "keyboard", redoKey);
	assert.deepEqual(await history(), { undo: h0.undo - 1, redo: h0.redo + 1 });
	await step("object move after the kernel's steps", "object.update", () => run("object.update", { id: o1, patch: { x: 0.5 } }), grow("move"));
	await step("undo the page's own edit (Ctrl+Z)", "keyboard", undoKey);
	await step("rollback to the checkpoint", "bridge.rollback", () => b.cdp.evaluate("window.__cozyclayKernel.bridge.rollback('before reload').then(r => ({ ok: true, message: JSON.stringify(r) }))"));
	rows.push({ label: "reload", sameScene: sameScene.length === 0, undo: [beforeReload.list.undo, afterReload.list.undo], checkpoints: afterReload.list.checkpoints, made, listedBefore: listed });
	const bad = rows.filter(row => row.equalCopy === false || row.equalKernel === false);
	console.log(`${rows.length} rows, ${bad.length} not equal`);
	assert.equal(bad.length, 0);
} catch (error) { failed = error; console.error(error); }
finally {
	writeFileSync(OUT, JSON.stringify({ fixture: FIXTURE, rows, failed: failed ? String(failed.stack ?? failed) : null }, null, 2));
	await b.close();
}
process.exit(failed ? 1 : 0);
