#!/usr/bin/env node
// Per-module traces of the picture group's JS modules that run without a page (node imports them as the page does):
// each exported function of a module called with inputs taken from the corpus documents (and fixed sweeps where a
// function takes a number), and what it answered. A lane checks its port of one module against these without the
// rest of the picture existing.
//   node module-cases.mjs --tree <dir> --corpus <dir> --out <dir>
// Writes <out>/<module>.jsonl: one line per call, { fn, args, out } (or { fn, args, threw: message } for a JS
// refusal). Typed arrays are written as { array, b64 } (little-endian bytes, base64); three.js objects as what a draw
// needs (type, matrixWorld, geometry attributes as typed arrays, material properties). Run twice into two folders and
// compare (cmp) to see it is the same.
import { mkdirSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { pathToFileURL } from "node:url";

const opt = {};
for (let i = 2; i < process.argv.length; i += 2) opt[process.argv[i].replace(/^--/, "")] = process.argv[i + 1];
if (!opt.tree || !opt.corpus || !opt.out) { console.error("usage: node module-cases.mjs --tree <dir> --corpus <dir> --out <dir>"); process.exit(2); }
const TREE = resolve(opt.tree), CORPUS = resolve(opt.corpus), OUT = resolve(opt.out);
mkdirSync(OUT, { recursive: true });
const load = (p) => import(pathToFileURL(join(TREE, p)).href);
const THREE = await import(pathToFileURL(join(TREE, "node_modules/three/build/three.module.js")).href);

const b64 = (a) => Buffer.from(a.buffer, a.byteOffset, a.byteLength).toString("base64");
function ser(v, depth = 0) {
	if (v === undefined) return { undefined: true };
	if (v === null || typeof v === "boolean" || typeof v === "string") return v;
	if (typeof v === "number") return Number.isFinite(v) ? v : { number: String(v) };
	if (typeof v === "function") return { fn: true };
	if (ArrayBuffer.isView(v)) return { array: v.constructor.name, b64: b64(v) };
	if (v instanceof Map) return { map: [...v.entries()].map(([k, x]) => [ser(k, depth + 1), ser(x, depth + 1)]) };
	if (v instanceof Set) return { set: [...v].map((x) => ser(x, depth + 1)) };
	if (v.isColor) return { color: [v.r, v.g, v.b] };
	if (v.isVector2 || v.isVector3 || v.isVector4 || v.isQuaternion) return { vec: v.toArray() };
	if (v.isEuler) return { euler: [v.x, v.y, v.z, v.order] };
	if (v.isMatrix3 || v.isMatrix4) return { mat: Array.from(v.elements) };
	if (v.isTexture) return { texture: { class: v.constructor.name, width: v.image?.width ?? null, height: v.image?.height ?? null, data: v.image?.data ? ser(v.image.data) : null, colorSpace: v.colorSpace, wrapS: v.wrapS, wrapT: v.wrapT, magFilter: v.magFilter, minFilter: v.minFilter, repeat: v.repeat.toArray(), offset: v.offset.toArray(), rotation: v.rotation, flipY: v.flipY } };
	if (v.isBufferGeometry) return { geometry: { attributes: Object.fromEntries(Object.entries(v.attributes).map(([k, a]) => [k, { itemSize: a.itemSize, normalized: a.normalized, data: ser(a.array) }])), index: v.index ? ser(v.index.array) : null, groups: v.groups, drawRange: [v.drawRange.start, v.drawRange.count === Infinity ? -1 : v.drawRange.count] } };
	if (v.isMaterial) { const o = { type: v.type }; for (const k of Object.keys(v)) { if (k.startsWith("_") || k === "uuid" || k === "id" || typeof v[k] === "function") continue; o[k] = ser(v[k], depth + 1); } if (v.uniforms) o.uniforms = Object.fromEntries(Object.entries(v.uniforms).map(([k, u]) => [k, ser(u?.value, depth + 1)])); return { material: o }; }
	if (v.isObject3D) {
		v.updateMatrixWorld(true);
		const nodes = [];
		v.traverse((n) => nodes.push({ type: n.type, name: n.name, visible: n.visible, matrixWorld: Array.from(n.matrixWorld.elements), renderOrder: n.renderOrder, castShadow: n.castShadow, receiveShadow: n.receiveShadow, layers: n.layers.mask, userData: ser(Object.fromEntries(Object.entries(n.userData).filter(([, x]) => typeof x !== "function" && !x?.isObject3D)), depth + 1),
			geometry: n.geometry ? ser(n.geometry, depth + 1) : undefined, material: n.material ? [n.material].flat().map((m) => ser(m, depth + 1)) : undefined, light: n.isLight ? { color: n.color?.toArray(), intensity: n.intensity, distance: n.distance, decay: n.decay, angle: n.angle, penumbra: n.penumbra } : undefined, count: n.isInstancedMesh ? n.count : undefined }));
		return { object3D: nodes };
	}
	if (depth > 12) return { deep: true };
	if (Array.isArray(v)) return v.map((x) => ser(x, depth + 1));
	const o = {}; for (const k of Object.keys(v)) o[k] = ser(v[k], depth + 1); return o;
}
const files = new Map();
function rec(module, fn, args, call) {
	let line;
	try { line = { fn, args: ser(args), out: ser(call()) }; } catch (e) { line = { fn, args: ser(args), threw: String(e?.message ?? e) }; }
	if (!files.has(module)) files.set(module, []);
	files.get(module).push(JSON.stringify(line));
}

// ---- inputs from the corpus --------------------------------------------------------------------------------------
const plan = JSON.parse(readFileSync(join(CORPUS, "plan.json"), "utf8"));
const docs = plan.docs.map((p) => ({ id: p.id, doc: JSON.parse(readFileSync(join(CORPUS, "docs", `${p.id}.json`), "utf8")) }));
const sceneOf = (d) => { const all = d?.scenes?.scenes ?? []; return all.find((s) => s.id === d?.scenes?.activeSceneId) ?? all[0]; };
const stages = docs.map(({ id, doc }) => ({ id, stage: sceneOf(doc)?.stage ?? {}, objects: sceneOf(doc)?.objects ?? [], frameCount: sceneOf(doc)?.shotDocument?.frameCount ?? 360 }));

// ---- stage-lighting.js ---------------------------------------------------------------------------------------------
{
	const m = await load("src/stage-lighting.js");
	for (const { id, stage } of stages) {
		rec("stage-lighting", "normalizeLighting", [stage.lighting], () => m.normalizeLighting(stage.lighting));
		rec("stage-lighting", "createKeyLight", [stage.keyLight], () => m.createKeyLight(stage.keyLight));
		for (const theme of ["dark", "light"]) for (const grid of [false, true]) rec("stage-lighting", "stageLook", [{ lighting: stage.lighting, keyLight: stage.keyLight, theme, grid }], () => m.stageLook({ lighting: m.normalizeLighting(stage.lighting), keyLight: m.createKeyLight(stage.keyLight), theme, grid }));
		rec("stage-lighting", "hazeRange", [stage.lighting?.fog], () => m.hazeRange(stage.lighting?.fog));
	}
	for (const preset of m.LIGHTING_PRESETS) for (const keep of [[], m.LIGHTING_KEEP_PATHS]) rec("stage-lighting", "applyLightingRecipe", [stages[0].stage, preset, keep], () => m.applyLightingRecipe(stages[0].stage, preset, keep));
	for (let f = -0.5; f <= 1.5; f += 0.125) rec("stage-lighting", "hazeRange", [f], () => m.hazeRange(f));
	rec("stage-lighting", "LIGHTING_RECIPES", [], () => m.LIGHTING_RECIPES);
}
// ---- object-look.js, light-blockers.js -------------------------------------------------------------------------------
{
	const m = await load("src/object-look.js"), b = await load("src/light-blockers.js");
	for (const { objects, frameCount } of stages) {
		for (const o of objects) {
			if (o.light) { rec("object-look", "normalizeObjectLight", [o.light], () => m.normalizeObjectLight(o.light)); for (const f of [0, 1, 7, 24, 100, frameCount - 1]) rec("object-look", "flickerAt", [o.id, f, o.light.flicker ?? 0], () => m.flickerAt(o.id, f, o.light.flicker ?? 0)); }
			if (o.glow) rec("object-look", "normalizeObjectGlow", [o.glow], () => m.normalizeObjectGlow(o.glow));
			rec("object-look", "objectLookFields", [o, { renderer: o.renderer }], () => m.objectLookFields(o, { renderer: o.renderer }));
		}
		rec("object-look", "practicalShadows", [objects.map((o) => o.id)], () => m.practicalShadows(objects));
		rec("object-look", "capPracticalLights", [objects.map((o) => o.id)], () => m.capPracticalLights(objects));
		rec("light-blockers", "blockedLights", [objects.map((o) => o.id)], () => b.blockedLights(objects));
	}
	for (const kind of ["point", "spot", "directional", "nothing"]) rec("object-look", "lightLibraryEntry", [kind], () => m.lightLibraryEntry(kind));
	for (let a = 0; a <= 1; a += 0.25) for (const f of [0, 3, 12, 48, 239]) rec("object-look", "flickerAt", ["light-1", f, a], () => m.flickerAt("light-1", f, a));
}
// ---- material-presets.js, material-textures.js, material-look.js -----------------------------------------------------
{
	const p = await load("src/material-presets.js"), t = await load("src/material-textures.js"), l = await load("src/material-look.js");
	const colours = new Set();
	for (const { objects } of stages) for (const o of objects) if (typeof o.color === "string") colours.add(o.color);
	for (const c of [...colours].sort().slice(0, 60)) for (const preset of [undefined, ...p.MATERIAL_PRESETS]) rec("material-presets", "lookTint", [c, preset], () => p.lookTint(c, preset));
	for (const { objects } of stages) for (const o of objects.slice(0, 40)) { rec("material-presets", "objectMaterialFields", [o, o.renderer], () => p.objectMaterialFields(o, o.renderer)); }
	for (const name of t.PATTERN_NAMES) rec("material-textures", "patternPixels", [name], () => t.patternPixels(name));
	const looks = new Map();
	for (const { objects } of stages) for (const o of objects) { const look = { color: o.color, material: o.material, finish: o.finish, opacity: o.opacity, renderer: o.renderer }; looks.set(JSON.stringify(look), look); }
	for (const look of [...looks.values()].slice(0, 400)) rec("material-look", "lookMaterial", [look], () => l.lookMaterial(look));
}
// ---- render-passes.js, offscreen-export.js -----------------------------------------------------------------------------
{
	const r = await load("src/render-passes.js"), x = await load("src/offscreen-export.js");
	for (const curve of ["linear", "log"]) for (const d of [0, 0.05, 0.5, 1, 2.5, 7, 13, 40, 80, 1e9]) { rec("render-passes", "depthGrey", [d, 0.1, 40, curve], () => r.depthGrey(d, 0.1, 40, curve)); }
	for (const curve of ["linear", "log"]) for (let g = 0; g <= 1; g += 0.125) rec("render-passes", "greyDistance", [g, 0.1, 40, curve], () => r.greyDistance(g, 0.1, 40, curve));
	for (const k of [...r.PASS_KINDS, "other"]) rec("render-passes", "passFileName", [k], () => r.passFileName(k));
	for (const [a, b] of [[0, 0], [0, 359], [1.4, 2.6], [-1, 3], [5, 4], [NaN, 2], [0, Infinity]]) rec("offscreen-export", "normalizeFrameRange", [a, b], () => x.normalizeFrameRange(a, b));
}
// ---- stage-hdr-builtins.js, stage-hdr-image.js ------------------------------------------------------------------------
{
	const bi = await load("src/stage-hdr-builtins.js"), im = await load("src/stage-hdr-image.js"), hd = await load("src/stage-hdr.js");
	for (const { id } of hd.HDR_BUILTINS) {
		rec("stage-hdr-builtins", "builtinEnvironmentPixels", [id, 64, 32], () => bi.builtinEnvironmentPixels(id, 64, 32));
		let px = null; try { px = bi.builtinEnvironmentPixels(id); } catch { px = null; }
		if (px) { rec("stage-hdr-builtins", "builtinEnvironmentPixels", [id], () => px); const map = { width: bi.BUILTIN_WIDTH, height: bi.BUILTIN_HEIGHT, data: px.data ?? px }; rec("stage-hdr-image", "analyzedMap", [id], () => im.analyzedMap(map)); rec("stage-hdr-image", "fitMap", [id, 256], () => im.fitMap(map, 256)); }
	}
	for (let w = 0; w <= 360; w += 45) rec("stage-hdr", "wrapDegrees", [w * 1.7 - 300], () => hd.wrapDegrees(w * 1.7 - 300));
	for (const { stage } of stages.slice(0, 40)) rec("stage-hdr", "normalizeHdrFields", [stage.lighting ?? {}], () => hd.normalizeHdrFields(stage.lighting ?? {}));
}
// ---- effects ------------------------------------------------------------------------------------------------------------
{
	const s = await load("src/effects/simulate.js"), st = await load("src/effects/state.js");
	for (const { id, objects, frameCount } of stages) {
		if (!objects.some((o) => o.renderer === "effect")) continue;
		const scene = { lookup: new Map(objects.map((o) => [o.id, o])), take: { fps: 24, objectTracks: {} } };
		rec("effects-state", "effectSceneOf", [objects.map((o) => o.id)], () => st.effectSceneOf(objects));
		for (const f of [0, 1, 12, 48, Math.floor(frameCount / 2), frameCount - 1]) {
			const drawn = { particles: [], segments: [] };
			rec("effects-simulate", "evaluateEffects", [id, f], () => { const stats = s.evaluateEffects(objects, scene, f, { particle: (q) => drawn.particles.push({ ...q }), segment: (sg) => drawn.segments.push(structuredClone(sg)) }); return { stats, ...drawn }; });
		}
	}
}
// ---- part-colours.js, proxy-figure-parts.js, looks --------------------------------------------------------------------
{
	const pc = await load("src/part-colours.js"), px = await load("src/proxy-figure-parts.js"), lk = await load("src/lowvis/looks/index.js");
	rec("part-colours", "PART_COLOURS", [], () => pc.PART_COLOURS);
	for (const name of ["mixamorigHips", "mixamorigSpine", "mixamorigHead", "mixamorigLeftArm", "mixamorigRightForeArm", "mixamorigLeftHand", "mixamorigRightUpLeg", "mixamorigLeftLeg", "mixamorigRightFoot", "mixamorigLeftToeBase", "Root", "unknown"]) rec("part-colours", "partForBone", [name], () => pc.partForBone(name));
	rec("part-colours", "paletteViolations", [pc.PART_COLOURS], () => pc.paletteViolations(pc.PART_COLOURS));
	for (const r of [-720, -90, 0, 45, 179, 180, 181, 400]) rec("proxy-figure-parts", "proxyYaw", [r], () => px.proxyYaw(r));
	rec("proxy-figure-parts", "buildProxyFigure", ["MeshStandardMaterial#888888"], () => px.buildProxyFigure(new THREE.MeshStandardMaterial({ color: 0x888888 })));
	const tints = new Set([undefined]);
	for (const { stage } of stages) for (const c of stage.characters ?? []) if (typeof c.tint === "string") tints.add(c.tint);
	for (const look of Object.keys(lk.LOOKS)) for (const tint of [...tints].slice(0, 6)) rec("looks", "build", [look, tint], () => lk.LOOKS[look]({ tint }).object3D);
}

for (const [module, lines] of files) writeFileSync(join(OUT, `${module}.jsonl`), `${lines.join("\n")}\n`);
console.log(JSON.stringify(Object.fromEntries([...files].map(([m, l]) => [m, l.length]))));
