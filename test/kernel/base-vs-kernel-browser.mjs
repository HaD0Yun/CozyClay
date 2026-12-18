#!/usr/bin/env node
// The base page and this page, the same user edits: each fixture opened as a box project in both, the same sequence
// of edits through the page's own action entry (window.__cozyclay.runStudioAction, origin "ui") and the keyboard's
// undo and redo, with values at both ends of their ranges, each alone. After each step the two pages' scenes (name,
// objects, cast rows, shots, timeline length, stage fields) are compared record by record and field by field, with the ids a
// page makes from its clock replaced by their order of appearance. Writes every difference to OUT.
// BASE_URL (default http://127.0.0.1:5606/app/) and STUDIO_URL (default http://127.0.0.1:5604/app/).
import { writeFileSync } from "node:fs";
import { openBrowser, fixture, waitFor, seedScript, outFile } from "./browser-harness.mjs";

const BASE = process.env.BASE_URL ?? "http://127.0.0.1:5606/app/", MINE = process.env.STUDIO_URL ?? "http://127.0.0.1:5604/app/";
const OUT = outFile("base-vs-kernel.json");
const NAMES = (process.env.FIXTURES ?? "01-sit-walk,02-lie,03-multi-shot,04-stacked-nested,05-overlap-gap,07-empty").split(",");

/** The steps for a scene read from the page: [label, kind, args] with kind an action id or "undo" / "redo". */
function steps(s) {
	const o = s.objects[0]?.id, p = s.people[0]?.id, shot = s.shots[0];
	const box = (x, z, size = [0.6, 0.4, 0.6]) => ({ name: "crate", recipe: { version: 1, parts: [{ id: "b1", shape: "box", size, position: [0, size[1] / 2, 0], rotation: [0, 0, 0], color: "#c2c6c8", roundness: 0.1 }] }, placement: { x, y: 0, z, rot: 0 } });
	return [
		["add a box", "object.sculpt", box(3, 2)],
		["add a box at the far edge", "object.sculpt", box(239, -239)],
		["add a thin tall box", "object.sculpt", box(-1, 3, [0.001, 3, 0.05])],
		...(o ? [
			["move", "object.update", { id: o, patch: { x: 1.25, z: -0.5 } }],
			["move past the limit", "object.update", { id: o, patch: { x: 500 } }],
			["move to the other limit", "object.update", { id: o, patch: { x: -240, z: 240 } }],
			["lift", "object.update", { id: o, patch: { y: 0.5 } }],
			["turn 180", "object.update", { id: o, patch: { rot: 180 } }],
			["turn -359", "object.update", { id: o, patch: { rot: -359 } }],
			["tilt", "object.update", { id: o, patch: { rotX: 15, rotZ: -10 } }],
			["scale small", "object.update", { id: o, patch: { scaleX: 0.01, scaleY: 0.01, scaleZ: 0.01 } }],
			["scale large", "object.update", { id: o, patch: { scaleX: 20, scaleY: 1, scaleZ: 3 } }],
			["rename", "object.rename", { id: o, name: "renamed table" }],
			["rename empty", "object.rename", { id: o, name: "" }],
			["recolour", "object.update", { id: o, patch: { color: "#aa3344" } }],
			["hide", "object.update", { id: o, patch: { hidden: true } }],
			["show", "object.update", { id: o, patch: { hidden: false } }],
			["undo", "undo"], ["undo", "undo"], ["redo", "redo"],
		] : []),
		...(p ? [
			["person move", "character.move", { characterId: p, x: 1.5, z: -3.5, rot: 20 }],
			["person move to the edge", "character.move", { characterId: p, x: 11, z: -11, rot: -180 }],
			["person sits", "character.update", { characterId: p, patch: { posture: "sit" } }],
			["person lies", "character.update", { characterId: p, patch: { posture: "lie" } }],
			["person stands", "character.update", { characterId: p, patch: { posture: "stand" } }],
			["person scale", "character.update", { characterId: p, patch: { scale: 0.2 } }],
			["person tint", "character.update", { characterId: p, patch: { tint: "#112233" } }],
			["pin at frame 1", "character.addWaypoint", { characterId: p, position: { x: 11, z: -10.5 }, frame: 1 }],
			["pin late", "character.addWaypoint", { characterId: p, position: { x: 2, z: -1 }, frame: 300 }],
			["pin sitting", "character.addWaypoint", { characterId: p, position: { x: 2, z: -0.5 }, frame: 340, posture: "sit" }],
			["pin move", "character.moveWaypoint", { characterId: p, frame: 300, position: { x: 2.5, z: -0.5 } }],
			["pin delete", "character.removeWaypoint", { characterId: p, frame: 300 }],
			["undo", "undo"], ["redo", "redo"],
			["person add standing", "character.add", { character: { model: "proxy-figure", name: "extra", x: -2, z: 2.5, posture: "stand" } }],
			["person add sitting by the first object", "character.add", { character: { model: "proxy-figure", name: "sitter", x: s.objects[0]?.x ?? 0, z: s.objects[0]?.z ?? 0, posture: "sit" } }],
			["undo", "undo"], ["undo", "undo"], ["redo", "redo"],
			["person delete", "character.remove", { characterId: p }],
			["undo", "undo"], ["redo", "redo"], ["undo", "undo"],
		] : []),
		...(o ? [
			["object delete", "object.remove", { ids: [o] }],
			["undo", "undo"], ["redo", "redo"], ["undo", "undo"],
		] : []),
		// the scene's name is the scenes store's own (the kernel's document does not hold it): its undo is the page's
		["scene rename", "scene.rename", { sceneId: s.sceneId, name: "second name" }],
		["move after the rename", "object.sculpt", box(-3, -3)],
		["undo", "undo"], ["undo", "undo"], ["redo", "redo"],
		["timeline shortest", "shot.setTimeline", { frameCount: 24 }],
		["timeline long", "shot.setTimeline", { frameCount: 2400 }],
		["shot add", "shot.create", {}],
		...(shot ? [
			["camera key add", "shot.addKey", { shotId: shot.id, frame: Math.min(shot.endFrame, shot.startFrame + 10) }],
			["shot rename", "shot.rename", { shotId: shot.id, name: "opening" }],
			["shot range", "shot.setRange", { shotId: shot.id, range: { startFrame: shot.startFrame, endFrameExclusive: shot.startFrame + 30 } }],
			["shot delete", "shot.remove", { shotId: shot.id }],
		] : []),
		["undo", "undo"], ["undo", "undo"], ["undo", "undo"], ["redo", "redo"],
	];
}

const rows = [];
let failed = null;
// one Chrome; the two pages run one after the other
const b = await openBrowser();
// the scene as the page autosaved it (its scene document: objects, cast rows, shot document, stage), the kernel block left out
const read = () => b.cdp.evaluate(`(() => {
	const saved = JSON.parse(localStorage.getItem("cozyclay.scenes.v5")), scene = saved.scenes.find(s => s.id === saved.activeSceneId) ?? saved.scenes[0];
	const { kernel, ...stage } = scene.stage;
	return { name: scene.name, objects: scene.objects, stage, shotDocument: scene.shotDocument };
})()`);
async function runAll(url, name) {
	const project = fixture(name);
	await loadStudioAt(url, project);
	const scene = await b.cdp.evaluate(`(() => ({ objects: window.__cozyclay.objects.map(o => ({ id: o.id })), people: window.__cozyclay.characters.map(c => ({ id: c.id })), shots: [] }))()`);
	const project0 = project.scenes.scenes.find(s => s.id === project.scenes.activeSceneId) ?? project.scenes.scenes[0];
	scene.shots = (project0.shotDocument?.shots ?? []).map(x => ({ id: x.id, startFrame: x.startFrame, endFrame: x.endFrame }));
	scene.sceneId = project0.id;
	const states = [];
	for (const [label, kind, args] of steps(scene)) {
		if (kind === "undo" || kind === "redo") await b.cdp.evaluate(`window.dispatchEvent(new KeyboardEvent("keydown", { key: "z", code: "KeyZ", ctrlKey: true, metaKey: true, shiftKey: ${kind === "redo"}, bubbles: true }))`);
		else await b.cdp.evaluate(`(() => { try { const r = window.__cozyclay.runStudioAction(${JSON.stringify(kind)}, ${JSON.stringify(args)}); return r?.ok ?? null; } catch (e) { return String(e.message); } })()`);
		await b.cdp.evaluate("new Promise(r => setTimeout(r, 700))"); // past the 400 ms autosave
		states.push({ label, state: await read() });
	}
	return states;
}
async function loadStudioAt(url, project) {
	const origin = new URL(url).origin;
	await b.cdp.send("Storage.clearDataForOrigin", { origin, storageTypes: "all" });
	if (b.cdp.seedId) await b.cdp.send("Page.removeScriptToEvaluateOnNewDocument", { identifier: b.cdp.seedId });
	const flag = `seed-${Date.now()}-${Math.random()}`;
	b.cdp.seedId = (await b.cdp.send("Page.addScriptToEvaluateOnNewDocument", { source: `if (!sessionStorage.getItem(${JSON.stringify(flag)})) { sessionStorage.setItem(${JSON.stringify(flag)}, "1"); ${seedScript(project)} }` })).identifier;
	const loaded = b.cdp.once("Page.loadEventFired");
	await b.cdp.send("Page.navigate", { url });
	await loaded;
	await waitFor("Studio", () => b.cdp.evaluate("Boolean(document.querySelector('canvas')) && Boolean(window.__cozyclay)"), { timeoutMs: 90000 });
	await b.cdp.evaluate("new Promise(r => setTimeout(r, 3000))");
}
/** Ids a page made from its clock, replaced by their order of first appearance; the fixture's own ids kept. */
function normalize(value, known) {
	const map = new Map();
	const text = JSON.stringify(value).replace(/"((?:sculpt|character|shot|camera-key|waypoint|object)-[A-Za-z0-9-]+|[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12})"/g, (whole, id) => {
		if (known.has(id)) return whole;
		if (!map.has(id)) map.set(id, `made-${map.size + 1}`);
		return `"${map.get(id)}"`;
	});
	return JSON.parse(text);
}
function differences(a, b, path = "") {
	if (JSON.stringify(a) === JSON.stringify(b)) return [];
	if (a && b && typeof a === "object" && typeof b === "object") {
		const keys = new Set([...Object.keys(a), ...Object.keys(b)]);
		return [...keys].flatMap(key => differences(a[key], b[key], `${path}.${key}`));
	}
	return [{ path, base: a, ui: b }];
}
try {
	for (const name of NAMES) {
		const known = new Set(JSON.stringify(fixture(name)).match(/"(?:sculpt|character|shot|camera-key|waypoint)[^"]*"/g)?.map(s => s.slice(1, -1)) ?? []);
		const base = await runAll(BASE, name), ui = await runAll(MINE, name);
		for (let i = 0; i < base.length; i++) {
			const a = normalize(base[i].state, known), c = normalize(ui[i].state, known);
			const rowsNow = differences(a, c).filter(row => !/\.made\b|\.updatedAt|\.createdAt/.test(row.path));
			rows.push({ fixture: name, step: i + 1, label: base[i].label, equal: rowsNow.length === 0, differences: rowsNow.slice(0, 6) });
			console.log(`${rowsNow.length ? "DIFF" : "same"} ${name} ${i + 1} ${base[i].label}${rowsNow.length ? " " + JSON.stringify(rowsNow.slice(0, 2)).slice(0, 300) : ""}`);
		}
	}
	const unequal = rows.filter(row => !row.equal);
	console.log(`${rows.length} steps compared, ${rows.length - unequal.length} the same, ${unequal.length} different`);
} catch (error) { failed = error; console.error(error); }
finally { writeFileSync(OUT, JSON.stringify({ rows, failed: failed ? String(failed.stack ?? failed) : null }, null, 2)); await b.close(); }
process.exit(failed ? 1 : 0);
