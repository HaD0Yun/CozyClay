#!/usr/bin/env node
// The told oracle of what a human project's motion ask is answered with on the kernel arm (bin/agent/human-kernel-motion.mjs
// fulfilAsks): the JS original over recorded (scene, spec) pairs, no model and no browser, recording what the JS
// computes and hands to the kernel, so a port (crate cc-told) can be held to it pair by pair (compare.mjs).
// That JS original (fulfilAsks with runMotion, and bin/agent/human-kernel-install.mjs) left this tree when the kernel
// bound crate cc-told (PORT-told.md, "Bound in the kernel"): run this with --tree <a checkout of commit 7ce50923>; the
// port's side on the bound kernel is native/kernel/crates/cc-kernel/src/bin/told-answer-kernel.rs.
//
//   node oracle-answer.mjs <facts pairs.json> <out dir> --bin <cozykernel> [--tree <dir>] [--set] [--shard i/n] [--only s] [--trace <dir> [--trace-every N] [--pool N] [--traced-only]]
//
// Per pair, as the 024c facts measure does it (facts-diff.mjs, kernel side): a human document on the kernel (one person
// per writer character at its place and heading, the clip's length as the timeline, one motion ask for all; --set: also
// a box per still writer prop), and the writer replaced by the recorded spec, compiled once by the writer's own tool
// with the writer's ids put on the Studio's rows. Recorded, per pair k (five digits), out/pairs/<k>.json:
//   { id, writer: [{ request, studio, variant, off, bodies, shapes, kept }] (what runMotion handed the writer: the
//     request text the writer reads, made from the document, and the scene it is given),
//     fulfil: [{ ask, ops, result }] (what the JS hands the kernel's fulfil: the install's patch ops and the result with
//     its told fields), observation: [text] (the kernel's fulfil answer text: the kernel's own words over that result),
//     parts: { <object id>: parts } (describe { parts: true }: the drawn parts measured on the Studio's meshes),
//     gaps: [{ args, answer, meshes: { <object id>: <mesh file> } }] (each contact_gaps query of the install's fit, its
//     answer, and the drawn triangle soups it measured: out/meshes/<sha256>.json { id, soups: [[x, y, z, ...], ...] },
//     each soup the corners of one mesh's triangles in the object's own frame, as gaps.js partsOf makes them) }
//   or { id, error }. The run's wall times and stamps are written as "#" (WALL below); compare.mjs compares the rest.
// --trace: module traces (as oracle-compile.mjs); a traced run's outputs are not the oracle's (a trace replays recorded
// calls, and motion-fit.mjs keeps state between calls: measured, traced pairs answer differently), so the outputs come
// from a run without --trace.
// The parts and the meshes come from the shape maker (src/sculpt-geometry.js buildSculptGroup on three.js): a port of
// the told group reads them from these files until it has its own (cc-shape).
import { createHash } from "node:crypto";
import { mkdirSync, mkdtempSync, readFileSync, writeFileSync, existsSync } from "node:fs";
import { registerHooks } from "node:module";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { encode } from "../js-value.mjs";

const argv = process.argv.slice(2), opt = (n, flag = false) => { const i = argv.indexOf(n); if (i < 0) return null; const v = flag ? true : argv[i + 1]; argv.splice(i, flag ? 1 : 2); return v; };
const tree = resolve(opt("--tree") ?? join(import.meta.dirname, "../../../../..")), BIN = opt("--bin"), SET = opt("--set", true), only = opt("--only"), traceDir = opt("--trace"), traceEvery = Number(opt("--trace-every") ?? 1), tracedOnly = opt("--traced-only", true), tracePool = Number(opt("--pool") ?? 16), shard = (opt("--shard") ?? "0/1").split("/").map(Number);
const [pairsFile, outDir] = argv;
if (!pairsFile || !outDir || !BIN) { console.error("usage: node oracle-answer.mjs <pairs.json> <out dir> --bin <cozykernel> [--tree <dir>] [--set] [--shard i/n] [--only s] [--trace <dir> [--trace-every N] [--pool N] [--traced-only]]"); process.exit(2); }
const scratch = mkdtempSync(join(tmpdir(), "told-answer-"));
Object.assign(process.env, { COZYCLAY_FIGURE: "cube", COZYCLAY_KERNEL_BIN: resolve(BIN), COZYCLAY_MOTION_ENGINE: "lowvis", COZYCLAY_CONFIG_DIR: scratch });
for (const k of ["COZYCLAY_KERNEL_MOTION", "LOWVIS_BALANCE_ASSIST", "COZYCLAY_MOTION_OFF"]) delete process.env[k];

const trace = traceDir ? await (await import("./trace-told.mjs")).installTold({ tree, pool: tracePool }) : null;
const url = p => pathToFileURL(join(tree, p)).href;
const T = p => import(url(p));
const three = await import(pathToFileURL(join(tree, "node_modules/three/build/three.module.js")).href);
const geometry = await T("src/sculpt-geometry.js");

// --- the recorder: the editor human-kernel-motion.mjs makes (human-kernel-install.mjs kernelEditor), with its describe
// and contactGaps watched ---
const REC = { current: null };
globalThis.__toldEditorRecord = REC;
const INSTALL = url("bin/agent/human-kernel-install.mjs"), WRAP = "told-oracle:install";
registerHooks({
	resolve(specifier, context, next) {
		const r = next(specifier, context);
		return r.url === INSTALL && context.parentURL !== WRAP && !context.parentURL?.endsWith("/oracle-answer.mjs") ? { ...r, url: WRAP, shortCircuit: true } : r;
	},
	load(u, context, next) {
		if (u === WRAP) return { format: "module", shortCircuit: true, source: `import * as R from ${JSON.stringify(INSTALL)};\nexport * from ${JSON.stringify(INSTALL)};\nexport async function kernelEditor(a) { const e = await R.kernelEditor(a); return globalThis.__toldEditorRecord.watch(e); }\n` };
		return next(u, context);
	},
});
const material = new three.MeshBasicMaterial();
const S = { Group: three.Group, Mesh: three.Mesh, SphereGeometry: three.SphereGeometry, BoxGeometry: three.BoxGeometry, material, buildSculptGroup: geometry.buildSculptGroup };
const sha = s => createHash("sha256").update(s).digest("hex");
/** The triangle soups gaps.js measures of each drawn object (partsOf: meshes in the object's own frame, scale kept). */
function soupsOf(objects, drawnGroups) {
	const root = drawnGroups(objects, S), out = {};
	root.updateWorldMatrix(true, true);
	for (const group of root.children) {
		const id = group.userData.sceneObjectId, place = new three.Vector3(), turn = new three.Quaternion(), scale = new three.Vector3();
		group.matrixWorld.decompose(place, turn, scale);
		const toOwn = new three.Matrix4().compose(place, turn, new three.Vector3(1, 1, 1)).invert(), m = new three.Matrix4(), one = new three.Matrix4(), soups = [];
		const walk = node => {
			if (!node.visible || node.userData?.beautyOnly) return;
			if (node.isMesh && node.layers.isEnabled(0) && node.geometry?.attributes?.position) for (let k = 0; k < (node.isInstancedMesh ? node.count : 1); k++) {
				m.multiplyMatrices(toOwn, node.matrixWorld);
				if (node.isInstancedMesh) { node.getMatrixAt(k, one); m.multiply(one); }
				const soup = node.geometry.index ? node.geometry.toNonIndexed() : node.geometry.clone();
				soups.push(Array.from(soup.getAttribute("position").clone().applyMatrix4(m).array));
			}
			for (const child of node.children) if (!child.userData?.sceneObjectId) walk(child);
		};
		for (const child of group.children) walk(child);
		if (soups.length) out[id] = soups;
	}
	return out;
}
const { drawnGroups } = await import(INSTALL);
REC.watch = editor => {
	const rec = REC.current;
	if (!rec) return editor;
	const describe = args => {
		const r = editor.describe(args);
		if (args?.parts === true) for (const row of r.objects ?? []) if (row.parts) rec.parts[row.id] = encode(row.parts);
		return r;
	};
	const contactGaps = args => {
		const meshes = {};
		for (const [id, soups] of Object.entries(soupsOf(editor.state.objects, drawnGroups))) {
			const text = JSON.stringify({ id, soups }), file = `${sha(text)}.json`;
			if (!existsSync(join(outDir, "meshes", file))) writeFileSync(join(outDir, "meshes", file), text);
			meshes[id] = file;
		}
		const done = answer => { rec.gaps.push({ args: encode(args), answer: encode(answer), meshes }); return answer; };
		const r = editor.contactGaps(args);
		return r && typeof r.then === "function" ? r.then(done) : done(r);
	};
	return { ...editor, describe, contactGaps };
};

const [{ startKernel }, { fulfilAsks }, { createCompileTool }, { figureOf }, { sceneShapes }] = await Promise.all([
	T("bin/agent/kernel-process.mjs"), T("bin/agent/human-kernel-motion.mjs"), T("src/lowvis/pi/compile-tool.mjs"), T("src/lowvis/studio/figure.js"), T("src/lowvis/pi/shapes.mjs"),
]);

// --- the writer: the recorded spec, compiled once by the writer's own tool (facts-diff.mjs recorded) ---
function recorded(pair, dir, rec) {
	return async ({ name, request, studio, variant, off, bodies = {}, shapes = null, kept = null, onCompiled = () => {}, onCall = () => {} }) => {
		rec.writer.push({ request, studio: encode(studio ?? null), variant, off, bodies: encode(bodies), shapes: encode(shapes), kept: encode(kept) });
		const ids = new Map(pair.scene.characters.map((c, i) => [c.id, studio?.characters?.[i]?.id ?? c.id]));
		const swap = text => [...ids].reduce((t, [a, b]) => (a === b ? t : t.replaceAll(`"${a}"`, `"${b}"`)), text);
		const { frames, figure, ...scene0 } = pair.scene;
		const scene = JSON.parse(swap(JSON.stringify({ ...scene0, frames }))), spec = JSON.parse(swap(JSON.stringify(pair.spec)));
		const tool = createCompileTool({ name, outDir: join(dir, name), clipFile: join(dir, name, "clip.json"), variant, off, bodies, figure: figureOf(), shapes: { ...(shapes ?? {}), ...sceneShapes(scene) } });
		const r = tool.call({ scene, spec });
		try { onCall({ n: r.n, status: r.status }, `motion ${r.n}: ${r.status}`); } catch { /* view */ }
		if (r.status !== "ok") return { final: null, report: `Made: nothing.\nMissing: the compile was ${r.status}: ${String(r.error).slice(0, 200)}`, missing: `the compile was ${r.status}: ${String(r.error).slice(0, 200)}`, wallMs: 1, compiles: 0, finished: true, calls: { shots: [{ n: r.n, status: r.status }] } };
		try { onCompiled({ n: r.n, scene: tool.state.last.scene, spec: tool.state.last.spec, clip: tool.clipFile, told: (r.told ?? []).map(t => t.line) }); } catch { /* view */ }
		const clip = JSON.parse(readFileSync(tool.clipFile, "utf8"));
		return { final: { clip: tool.clipFile, scene: tool.state.last.scene, spec: tool.state.last.spec, frames: clip.frameCount }, report: "Made: the recorded motion.\nMissing: none", missing: "none", wallMs: 5, compiles: 1, finished: true, calls: { shots: [{ n: r.n, status: "ok" }] } };
	};
}
async function depsFor(pair, dir, rec) {
	const [install, scene, attach, shapes] = await Promise.all([T("src/lowvis/studio/install.js"), T("src/lowvis/studio/scene.js"), T("src/lowvis/studio/attach.js"), T("src/lowvis/pi/shapes.mjs")]);
	return { runScene: recorded(pair, dir, rec), installClip: install.installClip, addStandIn: install.addStandIn, standInOf: install.standInOf, placeSetLater: install.placeSetLater, studioScene: scene.studioScene, eulerXYZ: attach.eulerXYZ, sceneShapes: shapes.sceneShapes, readClip: file => JSON.parse(readFileSync(file, "utf8")) };
}
const r3 = v => Math.round(v * 1000) / 1000;
function scriptOf(pair) {
	const lines = [`timeline(${Math.max(24, pair.scene.frames ?? 120)})`], names = [];
	pair.scene.characters.forEach((c, i) => {
		const name = `p${i}`;
		names.push(name);
		lines.push(`${name} = person(at=(${r3(c.at[0])}, ${r3(c.at[1])}), face=${Math.round(c.heading ?? 0)}${c.tint ? `, color="${c.tint}"` : ""}${c.scale && c.scale !== 1 ? `, scale=${c.scale}` : ""})`);
	});
	if (SET) (pair.scene.props ?? []).forEach((p, i) => {
		if (p.moves || p.line || !Array.isArray(p.size) || p.shape === "sphere" || p.size[1] < 0.05) return;
		lines.push(`s${i} = box(${p.size.map(r3).join(", ")}, at=(${r3(p.at[0])}, ${r3(p.at[2])})${p.turn ? `, turn=${Math.round(p.turn)}` : ""})`);
	});
	lines.push(`m1 = motion("replay", who=[${names.join(", ")}])`);
	return lines.join("\n");
}

// the run's wall times and stamps: written as "#" so two runs of the same tree give the same bytes
const WALL = new Set(["tookSeconds"]);
const STAMP = /\b(\d{8}-\d{6}(?:-[0-9a-f]{4})?)\b/g;
const timeless = v => JSON.parse(JSON.stringify(v, (k, x) => (WALL.has(k) ? "#" : typeof x === "string" ? x.replace(STAMP, "#") : x)));

const pairs = JSON.parse(readFileSync(pairsFile, "utf8"));
mkdirSync(join(outDir, "pairs"), { recursive: true }); mkdirSync(join(outDir, "meshes"), { recursive: true });
const index = [], t0 = performance.now();
for (let k = 0; k < pairs.length; k++) {
	const pair = pairs[k];
	if ((only && !pair.id.includes(only)) || k % shard[1] !== shard[0] || (tracedOnly && k % traceEvery !== 0)) continue;
	const name = String(k).padStart(5, "0"), dir = join(scratch, name), session = `s${k}`;
	const rec = { id: pair.id, writer: [], fulfil: [], observation: [], parts: {}, gaps: [] };
	REC.current = rec;
	if (k % traceEvery === 0) trace?.pairStart(k, 0);
	const kernel0 = startKernel();
	const kernel = { call: async (method, s, params) => { const r = await kernel0.call(method, s, params); if (method === "fulfil") rec.fulfil.push(encode(timeless(params))); return r; }, close: () => kernel0.close() };
	let out;
	try {
		await kernel.call("new", session, { form: "human" });
		await kernel.call("eval", session, { script: scriptOf(pair) });
		const answered = await fulfilAsks({ kernel, session, words: "replay", figure: "cube", env: process.env, deps: await depsFor(pair, dir, rec), memoryKey: `told-${k}` });
		rec.observation = answered.map(a => timeless(a.answer?.text ?? ""));
		out = timeless(rec);
		index.push({ k: name, id: pair.id, asks: answered.length });
	} catch (e) {
		out = { id: pair.id, error: String(e?.message ?? e) };
		index.push({ k: name, id: pair.id, error: out.error.slice(0, 200) });
	} finally { await kernel.close(); }
	trace?.pairEnd();
	REC.current = null;
	writeFileSync(join(outDir, "pairs", `${name}.json`), JSON.stringify(out));
	if (index.length % 20 === 0) process.stderr.write(`${index.length} pairs ${Math.round(performance.now() - t0)} ms\n`);
}
writeFileSync(join(outDir, "index.json"), JSON.stringify(index, null, 1));
if (trace) (await import("./trace-told.mjs")).finishTold(trace, traceDir);
console.log(JSON.stringify({ pairs: index.length, errors: index.filter(r => r.error).length, set: !!SET, ms: Math.round(performance.now() - t0) }));
