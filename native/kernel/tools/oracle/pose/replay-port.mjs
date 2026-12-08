#!/usr/bin/env node
// The pose oracle's replay against the kernel instead of the page: every recorded session (<run a>/sessions) is sent
// again to the native kernel (`cozykernel serve`, the `pose` method of CONTRACT.md) on the same project, and written
// as a session file the same way oracle.mjs writes it, for `node compare.mjs sessions <run a> <out>`.
//
//   node replay-port.mjs <cozykernel binary> <projects dir> <run a> <out dir> [--only id]
//
// Per step: `load` opens the project; `action` runs `pose { action: args.id, args, active, frame }` (active and frame:
// the Studio's selection and playhead, inputs the recording gives: the step before's editor state); `undo` and `redo`
// run `tx undo` / `tx redo` (nothing to step answers as the page does: nothing changes); every step then reads the
// document (`doc`) and writes `state.doc` as page.js DOC reads it. What the kernel does not have, it does not write:
// the editor (camera, Pose mode, focus, handles, pins, history) and the bones of the rigs are left out of `state`,
// and a step the kernel does not run (scrub, play, enter, leave, drag, the key bar's presses) changes nothing.
import { spawn } from "node:child_process";
import { mkdirSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { createInterface } from "node:readline";

const argv = process.argv.slice(2);
const opt = (name, fallback) => { const i = argv.indexOf(name); return i >= 0 ? argv[i + 1] : fallback; };
const [bin, projectsDir, runA, outDir] = argv.filter((a, i) => !a.startsWith("--") && !(i > 0 && argv[i - 1].startsWith("--")));
if (!bin || !projectsDir || !runA || !outDir) { console.error("usage: node replay-port.mjs <cozykernel> <projects dir> <run a> <out dir> [--only id]"); process.exit(2); }
const only = opt("--only", null);
mkdirSync(join(outDir, "sessions"), { recursive: true });

// ---- the kernel: one serve process, one request line at a time ----
const kernel = spawn(bin, ["serve"], { stdio: ["pipe", "pipe", "inherit"] });
const lines = createInterface({ input: kernel.stdout });
const waiting = [];
lines.on("line", (line) => waiting.shift()?.(JSON.parse(line)));
let nextId = 0;
const call = (method, params, session) => new Promise((resolve) => {
	waiting.push(resolve);
	kernel.stdin.write(JSON.stringify({ id: ++nextId, method, ...(session ? { session } : {}), params }) + "\n");
});

/** The active scene's cast rows as page.js DOC reads them from the exported project. */
function docOf(root) {
	const scenes = root.scenes ?? root.scenesDocument;
	const scene = scenes.scenes.find(s => s.id === scenes.activeSceneId) ?? scenes.scenes[0];
	return (scene.stage?.characters ?? []).map(c => ({ id: c.id, model: c.model, x: c.x, y: c.y, z: c.z, rot: c.rot, pose: c.pose ?? null,
		ikEdits: c.ikEdits ?? null, takeEdit: c.motionTake?.edit ?? null, takeBaked: c.motionTake?.baked ?? null, takeFrames: c.motionTake?.spec?.frames ?? null }));
}
function setupOf(root, recorded) {
	const scenes = root.scenes;
	const scene = scenes.scenes.find(s => s.id === scenes.activeSceneId) ?? scenes.scenes[0];
	const cast = (scene.stage?.characters ?? []).map(c => ({ id: c.id, model: c.model, hidden: Boolean(c.hidden) }));
	const out = { frameCount: scene.shotDocument?.frameCount ?? 360, cast };
	// the edit phase lists the rigged characters (a rig model, not a capsule figure)
	if ("rigs" in recorded) out.rigs = cast.filter(c => c.model !== "proxy-figure").map(c => c.id);
	out.active = recorded.active ?? null;
	return out;
}

const started = Date.now();
const files = readdirSync(join(runA, "sessions")).filter(f => f.endsWith(".json") && (!only || f.startsWith(only))).sort();
const counts = { sessions: 0, steps: 0, actions: 0, refusedNotBound: 0, kinds: {} };
for (const file of files) {
	const rec = JSON.parse(readFileSync(join(runA, "sessions", file), "utf8"));
	const id = file.replace(/\.(keys|fixoff)?\.?json$/, "").replace(/\.$/, "");
	const session = `s${counts.sessions}`;
	const text = readFileSync(join(projectsDir, `${id}.cclayproject`), "utf8");
	const opened = await call("open", { text }, session);
	if (!opened.ok) {
		// the kernel cannot open the project: the session says so at its first step and goes no further
		counts.openRefused = (counts.openRefused ?? 0) + 1;
		const first = rec.steps[0];
		writeFileSync(join(outDir, "sessions", file), JSON.stringify({ id: rec.id, setup: null, steps: [{ step: first?.step ?? 0, kind: first?.kind ?? "load", error: { code: opened.error?.code, message: opened.error?.message } }] }));
		continue;
	}
	const read = async () => (await call("doc", {}, session)).result.document;
	const steps = [];
	let setup = null, editor = rec.steps[0]?.state?.editor ?? {};
	for (const s of rec.steps) {
		const out = { step: s.step, kind: s.kind };
		if (s.args !== undefined) out.args = s.args;
		if (s.events !== undefined) out.events = s.events;
		if (s.kind === "action") {
			counts.actions++;
			const { id: action, ...rest } = s.args;
			const r = await call("pose", { action, args: rest, active: editor.active ?? rec.setup.active ?? null, frame: editor.frame ?? 0 }, session);
			out.receipt = r.ok ? r.result.receipt : { ok: false, code: r.error.code, message: r.error.message, output: null };
			if (out.receipt.code === "NOT_BOUND") counts.refusedNotBound++;
		} else if (s.kind === "undo" || s.kind === "redo") {
			await call("tx", { action: s.kind }, session);
		}
		if (s.error !== undefined && out.receipt === undefined) out.error = s.error;
		const root = await read();
		if (!setup) setup = setupOf(root, rec.setup);
		out.state = { doc: docOf(root) };
		steps.push(out);
		counts.kinds[s.kind] = (counts.kinds[s.kind] ?? 0) + 1;
		counts.steps++;
		editor = s.state?.editor ?? editor;
	}
	await call("close", {}, session);
	writeFileSync(join(outDir, "sessions", file), JSON.stringify({ id: rec.id, setup, steps }));
	counts.sessions++;
}
kernel.stdin.end();
console.log(JSON.stringify({ ...counts, seconds: (Date.now() - started) / 1000 }));
