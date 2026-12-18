#!/usr/bin/env node
// The page's camera modes answered by the page module (src/kernel/viewport, through src/kernel/bind/camera.js) against
// the JS recorded by modes-record.mjs (lane page-modes):
//   - every turntable run step by step through the page's own `sculptTurntable(call, ...)` on a session of the module
//     (the session camera-modules of camera.js, given to `install` as the viewport's), the session's editor eye read
//     back after each step (the main pane draws it while the turntable is open), then `close` giving the eye back;
//   - every lock run through `navLockRun` (the listeners and the browser's lock as the measure models them).
// Prints `PAGE-MODES-KERNEL PAGE n of N same through view.camera`.
//   node modes-page-replay.mjs <recorded dir>
import { createReadStream } from "node:fs";
import { join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { createInterface } from "node:readline";

const ROOT = resolve(fileURLToPath(new URL("../../../../..", import.meta.url)));
const page = await import(resolve(ROOT, "src/kernel/bind/camera.js"));
const { loadViewWasm } = await import(resolve(ROOT, "src/kernel/view-wasm.js"));
const dir = process.argv[2];
if (!dir) { console.error("usage: node modes-page-replay.mjs <recorded dir>"); process.exit(2); }
if (!page.cameraKernelState().kernel) { console.error(page.cameraKernelState().reason); process.exit(1); }
const kernel = await loadViewWasm();
// the mode calls answer on the viewport's session: here the session camera.js opened for itself
const uninstall = page.install({ view: "camera-modules" });

// the comparator of PORT-FULL.md line 1
function differ(a, b, path = "$") {
	if (typeof a === "number" && typeof b === "number") return a === b || Math.abs(a - b) <= 1e-5 * Math.max(1, Math.abs(a), Math.abs(b)) ? null : `${path}: ${a} != ${b}`;
	if (Array.isArray(a) && Array.isArray(b)) { if (a.length !== b.length) return `${path}: length ${a.length} != ${b.length}`; for (let i = 0; i < a.length; i++) { const d = differ(a[i], b[i], `${path}[${i}]`); if (d) return d; } return null; }
	if (a && b && typeof a === "object" && typeof b === "object") { const ka = Object.keys(a).sort(), kb = Object.keys(b).sort(); if (ka.join() !== kb.join()) return `${path}: keys ${ka} != ${kb}`; for (const k of ka) { const d = differ(a[k], b[k], `${path}.${k}`); if (d) return d; } return null; }
	return a === b ? null : `${path}: ${JSON.stringify(a)} != ${JSON.stringify(b)}`;
}
const VIEW = ["fullWidth", "fullHeight", "offsetX", "offsetY", "width", "height"];
const jsShape = (row) => ({ camera: { position: row.camera.position, quaternion: row.camera.quaternion, fov: row.camera.fov, aspect: row.camera.aspect, projection: row.camera.projection, view: row.camera.viewOffset ? VIEW.map((k) => row.camera.viewOffset[k]) : null }, target: row.target, grabbed: row.grabbed, spinning: row.spinning, events: row.events });
const eyeOf = () => kernel.view("view.state", { view: "camera-modules" }).state.cameras.editor;

const by = {}, kinds = {};
let all = 0, same = 0, eyeSame = 0, eyeAll = 0, restored = 0, runs = 0, shown = 0;
const started = performance.now();
let answering = 0;
for (const [file, fn] of [["orbit.jsonl", "orbitRun"], ["navlock.jsonl", "navLockRun"]]) {
	by[fn] = [0, 0];
	for await (const line of createInterface({ input: createReadStream(join(dir, file)) })) {
		if (!line) continue;
		const rec = JSON.parse(line), steps = rec.args[0];
		let got;
		const t = performance.now();
		if (fn === "orbitRun") {
			runs++;
			const before = JSON.stringify(eyeOf());
			const [open, ...rest] = steps;
			const id = `replay-${runs}`;
			page.sculptTurntable("open", { id, clientHeight: open.clientHeight, aspect: open.aspect, busy: open.busy });
			got = [];
			for (const s of rest) {
				const row = page.sculptTurntable(s.op, { id, ...s });
				got.push(jsShape(row));
				// the main pane's camera is the turntable's while it is open
				eyeAll++;
				const eye = eyeOf();
				if (!differ(eye.position, row.camera.position) && !differ(eye.quaternion, row.camera.quaternion) && !differ(eye.projection, row.camera.projection)) eyeSame++;
			}
			page.sculptTurntable("close", { id });
			if (JSON.stringify(eyeOf()) === before) restored++;
		} else {
			got = page.cameraCall("navLockRun", steps);
		}
		answering += performance.now() - t;
		for (let k = 0; k < rec.out.length; k++) {
			all++; by[fn][0]++;
			const d = differ(got[k], rec.out[k]);
			if (!d) { same++; by[fn][1]++; continue; }
			const kind = `${fn} ${d.split(":")[0].replace(/\[\d+\]/g, "")}`;
			kinds[kind] = (kinds[kind] ?? 0) + 1;
			if (shown++ < 8) console.error(`DIFF ${fn} ${rec.doc} step ${k}: ${d}`);
		}
	}
}
uninstall?.();
for (const [fn, [n, s]] of Object.entries(by)) console.log(`${fn}: ${n} steps, ${s} same`);
for (const [k, n] of Object.entries(kinds)) console.log(`kind ${k}: ${n}`);
console.log(`turntable in the main pane: ${eyeSame} of ${eyeAll} steps the session's editor eye stood where the turntable's camera stood; editor eye given back ${restored} of ${runs}`);
console.log(`${page.cameraCall("pageModesSign")} PAGE ${same} of ${all} same through view.camera; answers ${(answering / 1000).toFixed(3)} s, whole ${((performance.now() - started) / 1000).toFixed(3)} s`);
process.exit(same === all ? 0 : 1);
