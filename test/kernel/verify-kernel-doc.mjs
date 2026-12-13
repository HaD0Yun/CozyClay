#!/usr/bin/env node
// src/kernel/kernel-doc.js against the WASM kernel the page loads (src/kernel/viewport/cc_viewport_bg.wasm), on edits made by rule:
// from every fixture document, N random edit sequences of the kinds the Studio's panels make (move, turn, scale,
// rename, recolour, hide, add, delete, reorder objects; move, turn, posture, tint, scale, pins of people; add, delete,
// rename, range, camera keys of shots; stage fields; timeline length; the project's name), each edit sent as the
// patch sceneOps writes. Checked per edit: the kernel takes it or refuses it with a code (never a crash); taken, the
// kernel's own document equals the page's scene record for record and field for field; the delta it answers, applied
// to the page's copy (applyDelta), gives the kernel's document byte for byte; a refused one leaves the kernel as it was.
// Also: undo of every taken edit puts the previous scene back. Prints counts; N from argv (default 60).
import assert from "node:assert/strict";
import { readFileSync, readdirSync } from "node:fs";
import { loadKernelWasm, kernelResult } from "../../src/kernel/kernel-wasm.js";
import { activeScene, applyDelta, sceneDifferences, sceneOps } from "../../src/kernel/kernel-doc.js";

const N = Number(process.argv[2] ?? 60);
const root = new URL("../../native/kernel/fixtures/", import.meta.url);
const names = readdirSync(root).filter(f => f.endsWith(".cclayproject")).map(f => f.slice(0, -13)).sort();
const kernel = await loadKernelWasm();
let seed = 20261208;
const random = () => { seed = (seed * 1103515245 + 12345) % 2147483648; return seed / 2147483648; };
const pick = list => list[Math.floor(random() * list.length)];
const round = (v, step = 0.01) => Math.round(v / step) * step;
const clone = value => JSON.parse(JSON.stringify(value));

let made = 0;
const box = () => ({ id: `sculpt-page-${++made}`, name: `thing ${made}`, renderer: "sculpt", x: round(random() * 8 - 4), y: 0, z: round(random() * 8 - 4), rot: 0, rotX: 0, rotZ: 0, scaleX: 1, scaleY: 1, scaleZ: 1, path: null, color: "#c2c6c8", parent: null, attach: null, hidden: false,
	recipe: { version: 1, parts: [{ id: "b1", shape: "box", size: [0.5, 0.5, 0.5], position: [0, 0.25, 0], rotation: [0, 0, 0], color: "#c2c6c8", roundness: 0.1 }] }, footprint: { width: 0.5, depth: 0.5 }, height: 0.5 });
const person = () => ({ id: `character-page-${++made}`, model: "proxy-figure", posture: pick(["stand", "sit", "lie"]), x: round(random() * 6 - 3), y: 0, z: round(random() * 6 - 3), rot: round(random() * 360 - 180, 1), hidden: false, parent: null, tint: null, pose: null, identityImage: null, scale: 1, subject: "", layer: { waypoints: [] }, ikEdits: null, motionTake: null });
const shotRecord = (start, end) => ({ id: `shot-page-${++made}`, name: `Shot ${made}`, startFrame: start, endFrame: end, cameraKeys: [{ id: `camera-key-page-${made}`, frame: start, framing: { pos: { x: 0, y: 1.6, z: 6 }, yaw: 0, pitch: 0, fovDeg: 45 } }], camera: { mode: "keys", followCam: null, cameraRail: null, railFollow: null, craneHeight: null, dollyTiming: null } });

/** One edit of the page's scene, as a panel makes it; null when the scene has nothing it applies to. */
const EDITS = {
	move: s => { const o = s.objects.length && pick(s.objects); if (!o) return null; o.x = round(o.x + random() * 2 - 1); o.z = round(o.z + random() * 2 - 1); return "object move"; },
	turn: s => { const o = s.objects.length && pick(s.objects); if (!o) return null; o.rot = round(random() * 359.98 - 180); return "object turn"; },
	scale: s => { const o = s.objects.length && pick(s.objects); if (!o) return null; o.scaleX = round(0.5 + random() * 2); o.scaleY = round(0.5 + random()); return "object scale"; },
	rename: s => { const o = s.objects.length && pick(s.objects); if (!o) return null; o.name = pick(["chair", "a table", "Kiste 2", "", "x".repeat(240)]); return "object rename"; },
	recolour: s => { const o = s.objects.length && pick(s.objects); if (!o) return null; o.color = pick(["#ff0000", "#00aa44", "#123456"]); return "object recolour"; },
	hide: s => { const o = s.objects.length && pick(s.objects); if (!o) return null; o.hidden = !o.hidden; return "object hide"; },
	addObject: s => { s.objects.splice(Math.floor(random() * (s.objects.length + 1)), 0, box()); return "object add"; },
	deleteObject: s => { if (!s.objects.length) return null; s.objects.splice(Math.floor(random() * s.objects.length), 1); return "object delete"; },
	reorder: s => { if (s.objects.length < 2) return null; s.objects.push(s.objects.shift()); return "object reorder"; },
	far: s => { const o = s.objects.length && pick(s.objects); if (!o) return null; o.x = pick([239.99, -240, 500]); return "object at the edge"; },
	personMove: s => { const c = s.stage.characters.length && pick(s.stage.characters); if (!c) return null; c.x = round(random() * 6 - 3); c.z = round(random() * 6 - 3); c.rot = round(random() * 359 - 179, 1); return "person move"; },
	posture: s => { const c = s.stage.characters.length && pick(s.stage.characters); if (!c) return null; c.posture = pick(["stand", "sit", "lie"]); return "person posture"; },
	tint: s => { const c = s.stage.characters.length && pick(s.stage.characters); if (!c) return null; c.tint = pick([null, "#2f6fd0", "#d03030"]); c.scale = pick([1, 0.6, 1.4, 3]); return "person tint and scale"; },
	pinAdd: s => {
		const c = s.stage.characters.length && pick(s.stage.characters); if (!c) return null;
		const pins = c.layer?.waypoints ?? [], last = pins.at(-1)?.frame ?? 0, frame = last + 12 + Math.floor(random() * 40);
		if (frame >= (s.shotDocument?.frameCount ?? 360)) return null;
		c.layer = { ...(c.layer ?? {}), waypoints: [...pins, { id: `waypoint-page-${++made}`, frame, x: round((pins.at(-1)?.x ?? c.x) + random() - 0.5), z: round((pins.at(-1)?.z ?? c.z) + random() - 0.5), heading: null, y: 0 }] };
		return "pin add";
	},
	pinMove: s => { const c = s.stage.characters.find(c => c.layer?.waypoints?.length); if (!c) return null; const p = pick(c.layer.waypoints); p.x = round(p.x + random() * 0.4 - 0.2); return "pin move"; },
	pinDelete: s => { const c = s.stage.characters.find(c => c.layer?.waypoints?.length); if (!c) return null; c.layer.waypoints.pop(); return "pin delete"; },
	pinTooClose: s => { const c = s.stage.characters.find(c => c.layer?.waypoints?.length); if (!c) return null; const p = c.layer.waypoints.at(-1); c.layer.waypoints.push({ ...p, id: `waypoint-page-${++made}`, frame: p.frame + 2 }); return "pin too close (the kernel refuses)"; },
	addPerson: s => { s.stage.characters.push(person()); return "person add"; },
	deletePerson: s => { if (!s.stage.characters.length) return null; s.stage.characters.splice(Math.floor(random() * s.stage.characters.length), 1); return "person delete"; },
	shotAdd: s => {
		s.shotDocument ??= { version: 8, frameCount: 360, waypoints: [], shots: [] };
		const end = s.shotDocument.shots.reduce((m, x) => Math.max(m, x.endFrame), -1);
		if (end + 30 >= s.shotDocument.frameCount) return null;
		s.shotDocument.shots.push(shotRecord(end + 1, end + 24)); return "shot add";
	},
	shotDelete: s => { const shots = s.shotDocument?.shots; if (!shots?.length) return null; shots.splice(Math.floor(random() * shots.length), 1); return "shot delete"; },
	shotRename: s => { const x = s.shotDocument?.shots?.length && pick(s.shotDocument.shots); if (!x) return null; x.name = pick(["opening", "Shot 9", "two-shot"]); return "shot rename"; },
	shotRange: s => { const x = s.shotDocument?.shots?.length && s.shotDocument.shots.at(-1); if (!x || x.endFrame - x.startFrame < 4) return null; x.endFrame -= 2; x.cameraKeys = x.cameraKeys.filter(k => k.frame <= x.endFrame); return "shot range"; },
	keyAdd: s => { const x = s.shotDocument?.shots?.length && pick(s.shotDocument.shots); if (!x) return null; const frame = x.startFrame + 1 + Math.floor(random() * Math.max(1, x.endFrame - x.startFrame)); if (frame > x.endFrame || x.cameraKeys.some(k => k.frame === frame)) return null; x.cameraKeys = [...x.cameraKeys, { id: `camera-key-page-${++made}`, frame, framing: { pos: { x: round(random() * 4), y: 1.5, z: 5 }, yaw: round(random() - 0.5, 0.001), pitch: 0, fovDeg: 40 } }].sort((a, b) => a.frame - b.frame); return "camera key add"; },
	keyEase: s => { const x = s.shotDocument?.shots?.find(x => x.cameraKeys.length); if (!x) return null; x.cameraKeys[0] = { ...x.cameraKeys[0], ease: pick(["linear", "easeIn", "easeOut"]) }; return "camera key ease"; },
	stage: s => { s.stage.shotAspect = pick(["16:9", "2.39:1", "4:3", "1:1"]); s.stage.environment = pick(["", "a kitchen", "night street"]); return "stage fields"; },
	timeline: s => { s.shotDocument ??= { version: 8, frameCount: 360, waypoints: [], shots: [] }; const last = Math.max(0, ...s.shotDocument.shots.map(x => x.endFrame), ...s.stage.characters.flatMap(c => c.layer?.waypoints?.map(p => p.frame) ?? [])); s.shotDocument.frameCount = Math.max(last + 1, 24, pick([24, 240, 480, 28800])); return "timeline length"; },
};

const counts = {}, refusals = {};
let edits = 0, taken = 0, refused = 0, undone = 0;
for (const name of names) {
	const document = JSON.parse(readFileSync(new URL(`${name}.cclayproject`, root), "utf8"));
	for (let run = 0; run < N; run++) {
		const session = `${name}-${run}`;
		let copy = kernelResult(kernel.call({ method: "open", session, params: { document } })) && kernelResult(kernel.call({ method: "doc", session })).document;
		let revision = 1, name1 = copy.name;
		for (let i = 0; i < 8; i++) {
			const page = clone(activeScene(copy)), kind = pick(Object.keys(EDITS)), label = EDITS[kind](page);
			if (!label) continue;
			const pageName = random() < 0.05 ? `renamed ${run}` : name1;
			const ops = sceneOps(page, activeScene(copy), { pageName, kernelName: copy.name });
			if (!ops.length) continue;
			edits++; counts[label] = (counts[label] ?? 0) + 1;
			const answer = kernel.call({ method: "patch", session, params: { ops, base: revision } });
			const now = kernelResult(kernel.call({ method: "doc", session }));
			if (!answer.ok) {
				refused++; if (process.env.SHOW) console.log(label, answer.error.message, answer.error.path, JSON.stringify(ops).slice(0, 300)); refusals[`${label}: ${answer.error.code}`] = (refusals[`${label}: ${answer.error.code}`] ?? 0) + 1;
				assert.equal(now.revision, revision, "a refused patch leaves the revision");
				assert.equal(JSON.stringify(now.document), JSON.stringify(copy), "a refused patch leaves the document");
				continue;
			}
			taken++;
			const rows = sceneDifferences(page, activeScene(now.document));
			// the kernel clamps a value past the Studio's limits (CONTRACT.md 4.6): the only difference allowed, and it says so in the record
			const clamped = rows.filter(row => !(label === "object at the edge" && /\.(x|z)$/.test(row.path) && Math.abs(row.kernel) <= 240));
			assert.deepEqual(clamped, [], `${name} ${label}: the kernel holds the page's scene`);
			const applied = applyDelta(copy, answer.result.delta, revision);
			assert.equal(JSON.stringify(applied), JSON.stringify(now.document), `${name} ${label}: the delta gives the kernel's document`);
			assert.equal(applied.name, pageName);
			// undo puts the scene before the edit back, redo the edit again
			const before = copy;
			kernelResult(kernel.call({ method: "tx", session, params: { action: "undo" } }));
			const back = kernelResult(kernel.call({ method: "doc", session })).document;
			assert.deepEqual(sceneDifferences(activeScene(before), activeScene(back)), [], `${name} ${label}: undo`);
			kernelResult(kernel.call({ method: "tx", session, params: { action: "redo" } }));
			const again = kernelResult(kernel.call({ method: "doc", session }));
			assert.equal(JSON.stringify(again.document), JSON.stringify(now.document), `${name} ${label}: redo`);
			undone++;
			copy = again.document; revision = again.revision; name1 = copy.name;
		}
		kernel.call({ method: "close", session });
	}
}
assert.equal(undone, taken, "every accepted edit survives undo and redo");
console.log(`PASS ${edits} edits on ${names.length} fixtures x ${N} runs: ${taken} taken (each equal in the kernel, its delta equal to the kernel's document, undo and redo equal), ${refused} refused with a code and nothing changed`);
console.log(`edits by kind: ${JSON.stringify(counts)}`);
console.log(`refusals: ${JSON.stringify(refusals)}`);
