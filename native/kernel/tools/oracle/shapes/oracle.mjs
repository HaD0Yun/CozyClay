#!/usr/bin/env node
// The shape oracle: runs the JS ORIGINAL of a tree (src/sculpt*) over a case list (cases.mjs) and writes what every
// part of the shape maker answers, so the Rust port (crates/cc-shape) can be compared with it (compare.mjs).
//   node oracle.mjs --root <tree> --cases <cases-<set>.jsonl> --out <dir> [--trace N] [--shard i/n] [--only id,id]
// Per case it writes <out>/cases/<id>.json and, for its typed arrays, <out>/cases/<id>.bin ({"$":"f32","bin":[byte
// offset, count]}, js-value.mjs forms); <out>/index-<i>.json lists the cases of the shard.
//
// What a case holds (every value is what the JS returned, nothing is recomputed here):
//   recipe  normalizeSculptRecipe and normalizeSculptRecipeKeeping of the input (or patchSculptRecipe and
//           patchSculptRecipeKeeping for an edit list); a refusal's sculptRefusalPath and sculptRefusalExample
//   box     sculptBounds, sculptStandingBox (and the stored box of an objects case, as stored)
//   report  sculptBuildReport (default limit and 120), sculptSurfaceReport
//   expand  expandSculptParts (object-frame matrices)
//   group   buildSculptGroup with the default look (full arrays in a traced case, else mesh.mjs digests): per mesh its name, kind, transform, shadows, vertexColors, whether
//           solid steps (op parts) act on it, its geometry (attributes, index, groups) and a scatter's instances;
//           the console.warn lines the build printed; the thumbnail camera of the group (sculptThumbCamera)
//   trace   (a case cases.mjs marked trace, and every Nth case with --trace N) the modules one by one, so a module can be ported against its own
//           inputs and outputs: per drawn part the point functions (latheRows, tubeCentre, tubeRadii, loftRings,
//           convexPoints, samples), the shape's geometry without detail, with detail, the solid steps' inputs (each
//           tool's geometry and matrix) and answer, the gradient colours, the repeat copies, a scatter's instances;
//           sculptViewPolygons at four views; a reference compare against a picture drawn from the next case's
//           silhouette (generated input: no picture is recorded in the corpus)
// The six scatter items (scatterItem) are written once as the case "scatter-items" of every shard 0.
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { encode } from "../js-value.mjs";
import { arrayDigest, digestGeometry } from "./mesh.mjs";

const argv = process.argv.slice(2), opt = (n, d = null) => { const i = argv.indexOf(n); return i < 0 ? d : argv[i + 1]; };
const root = resolve(opt("--root", ".")), casesFile = opt("--cases"), out = opt("--out");
const traceEvery = Number(opt("--trace", "0")), [shard, shards] = (opt("--shard", "0/1")).split("/").map(Number);
const only = opt("--only") ? new Set(opt("--only").split(",")) : null;
if (!casesFile || !out) { console.error("usage: node oracle.mjs --root <tree> --cases <file> --out <dir> [--trace N] [--shard i/n] [--only ids]"); process.exit(2); }

const load = (path) => import(pathToFileURL(join(root, path)).href);
const [THREE, R, P, REP, RP, EX, G, D, C, CSG, SC, SI, RPT, CU, LR, LC, SH, CMP, TH] = await Promise.all([
	load("node_modules/three/build/three.module.js"), load("src/sculpt-recipe.js"), load("src/sculpt-recipe-partial.js"),
	load("src/sculpt-report.js"), load("src/sculpt-refusal-path.js"), load("src/sculpt-shape-examples.js"),
	load("src/sculpt-geometry.js"), load("src/sculpt-detail.js"), load("src/sculpt-colours.js"), load("src/sculpt-csg.js"),
	load("src/sculpt-scatter.js"), load("src/sculpt-scatter-items.js"), load("src/sculpt-repeat.js"),
	load("src/sculpt-shapes-curved.js"), load("src/sculpt-loft-rings.js"), load("src/sculpt-shapes-loft-convex.js"),
	load("src/sculpt-shapes.js"), load("src/sculpt-compare.js"), load("src/sculpt-thumb.js"),
]);

// ---- writing: one json and one bin per case
function writer() {
	const chunks = [];
	let size = 0;
	const typed = (array, tag) => {
		const bytes = Buffer.from(array.buffer, array.byteOffset, array.byteLength);
		const at = size;
		chunks.push(Buffer.from(bytes));
		size += bytes.length;
		return { $: tag, bin: [at, array.length] };
	};
	return { value: (v) => encode(v, { typed, shared: false }), bin: () => Buffer.concat(chunks, size) };
}

/** A BufferGeometry as plain data: every attribute (its item size and values), the index as u32, the groups; in a
 *  case without full arrays (not traced) its digest (mesh.mjs digestGeometry) instead. */
let full = false;
function geometryData(geometry) {
	if (!geometry) return null;
	const data = plainGeometry(geometry);
	return full ? data : { digest: digestGeometry(data) };
}
function plainGeometry(geometry) {
	const attributes = {};
	for (const [name, attribute] of Object.entries(geometry.attributes)) {
		attributes[name] = { size: attribute.itemSize, normalized: attribute.normalized === true, array: Float32Array.from(attribute.array) };
	}
	return { attributes, index: geometry.index ? Uint32Array.from(geometry.index.array) : null, groups: geometry.groups.map((g) => ({ ...g })), drawRange: { start: geometry.drawRange.start, count: Number.isFinite(geometry.drawRange.count) ? geometry.drawRange.count : null } };
}

/** console.warn lines printed while `fn` runs. */
function warned(fn) {
	const lines = [], warn = console.warn;
	console.warn = (...args) => lines.push(args.map(String).join(" "));
	try { return { value: fn(), warnings: lines }; } finally { console.warn = warn; }
}
const attempt = (fn) => { try { return { ok: fn() }; } catch (error) { return { threw: String(error?.message ?? error) }; } };

const LATHE_STEPS = (part) => Math.min(12, Math.ceil(120 / (part.profile.length - 1))); // sculpt-geometry-shapes.js latheGeometry
const TUBE_STEPS = (part) => Math.min(24, Math.max(4, Math.ceil(128 / (part.closed ? part.path.length : part.path.length - 1)))); // tubeGeometry
const SPECS = SH.SCULPT_SHAPE_SPECS;
const builds = (part) => SPECS[part.shape] && part.shape !== "scatter";

function meshData(mesh, parts) {
	const steps = parts.filter((step) => step.op && step.parent === mesh.name);
	const row = {
		name: mesh.name, kind: mesh.isInstancedMesh ? "instanced" : "mesh",
		position: mesh.position.toArray(), quaternion: mesh.quaternion.toArray(), scale: mesh.scale.toArray(),
		castShadow: mesh.castShadow, receiveShadow: mesh.receiveShadow, vertexColors: [mesh.material].flat().map((m) => m.vertexColors === true),
		solidSteps: steps.map((step) => step.id), geometry: geometryData(mesh.geometry),
	};
	if (mesh.isInstancedMesh) {
		const arr = (a, size) => (full ? Float32Array.from(a) : { digest: arrayDigest(Float32Array.from(a), size) });
		row.instances = { count: mesh.count, matrix: arr(mesh.instanceMatrix.array, 16), color: mesh.instanceColor ? arr(mesh.instanceColor.array, 3) : null, boundingBox: mesh.boundingBox ? { min: mesh.boundingBox.min.toArray(), max: mesh.boundingBox.max.toArray() } : null };
	}
	return row;
}

/** A 96 x 96 RGBA picture: light ground, the polygons dark (what referenceMask reads as a subject). */
function silhouettePicture(polygons) {
	const width = 96, height = 96, data = new Uint8ClampedArray(width * height * 4).fill(245);
	const points = polygons.flat();
	if (!points.length) return { width, height, data };
	const xs = points.map((p) => p[0]), ys = points.map((p) => p[1]);
	const [x0, x1, y0, y1] = [Math.min(...xs), Math.max(...xs), Math.min(...ys), Math.max(...ys)];
	const span = Math.max(x1 - x0, y1 - y0) || 1;
	const inside = (polygon, x, y) => { let c = false; for (let i = 0, j = polygon.length - 1; i < polygon.length; j = i++) { const [xi, yi] = polygon[i], [xj, yj] = polygon[j]; if ((yi > y) !== (yj > y) && x < ((xj - xi) * (y - yi)) / (yj - yi) + xi) c = !c; } return c; };
	for (let py = 0; py < height; py += 1) for (let px = 0; px < width; px += 1) {
		const x = x0 + ((px + 0.5) / width - 0.1) * span * 1.25, y = y1 - ((py + 0.5) / height - 0.1) * span * 1.25;
		if (polygons.some((polygon) => inside(polygon, x, y))) { const k = (py * width + px) * 4; data[k] = 40; data[k + 1] = 40; data[k + 2] = 40; }
		data[(py * width + px) * 4 + 3] = 255;
	}
	return { width, height, data };
}

function traceCase(recipe, parts, next) {
	const drawn = parts.filter((part) => SPECS[part.shape]);
	const trace = { parts: [] };
	for (const part of drawn) {
		const row = { id: part.id, shape: part.shape, op: part.op ?? null };
		const points = {};
		if (part.shape === "lathe") points.latheRows = attempt(() => CU.latheRows(part, LATHE_STEPS(part)));
		if (part.shape === "tube") {
			const centre = attempt(() => CU.tubeCentre(part, TUBE_STEPS(part)));
			points.tubeCentre = centre;
			if (centre.ok) points.tubeRadii = attempt(() => CU.tubeRadii(part, centre.ok));
		}
		if (part.shape === "loft") points.loftRings = attempt(() => LR.loftRings(part));
		if (part.shape === "convex") points.convexPoints = attempt(() => LC.convexPoints(part));
		if (SPECS[part.shape].samples) points.samples = attempt(() => SPECS[part.shape].samples(part));
		row.points = points;
		row.repeatCopies = attempt(() => RPT.repeatCopies(part));
		if (builds(part)) {
			const raw = warned(() => attempt(() => G.sculptPartGeometry({ ...part, detail: undefined })));
			row.raw = raw.value.ok ? geometryData(raw.value.ok) : raw.value;
			if ((part.detail?.amount ?? 0) > 0 && raw.value.ok) row.detailed = geometryData(D.applySculptDetail(raw.value.ok.clone(), part));
		}
		if (!part.op && part.shape === "scatter") {
			const mesh = SC.scatterMesh(part, new THREE.MeshStandardMaterial());
			row.scatter = { count: mesh.count, matrix: Float32Array.from(mesh.instanceMatrix.array), boundingBox: { min: mesh.boundingBox.min.toArray(), max: mesh.boundingBox.max.toArray() } };
			C.applySculptColours(mesh, part);
			row.scatter.color = mesh.instanceColor ? Float32Array.from(mesh.instanceColor.array) : null;
		}
		const steps = parts.filter((step) => step.op && step.parent === part.id);
		if (!part.op && builds(part) && steps.length) {
			const tools = steps.map((step) => ({ id: step.id, op: step.op, matrix: step.matrix, geometry: (() => { const t = attempt(() => G.sculptPartGeometry(step)); return t.ok ? geometryData(t.ok) : t; })() }));
			const base = attempt(() => G.sculptPartGeometry(part));
			if (base.ok) {
				const cut = warned(() => CSG.cutSculptGeometry(base.ok, part, parts, G.sculptPartGeometry));
				row.solid = { partMatrix: part.matrix, input: "the part's geometry: detailed, or raw when it has no detail", tools, output: geometryData(cut.value), warnings: cut.warnings };
			}
		}
		if (!part.op && builds(part) && part.gradient) {
			const g = attempt(() => G.sculptPartGeometry(part));
			if (g.ok) {
				const mesh = new THREE.Mesh(g.ok, new THREE.MeshStandardMaterial());
				C.applySculptColours(mesh, part);
				row.colours = Float32Array.from(mesh.geometry.getAttribute("color").array);
			}
		}
		trace.parts.push(row);
	}
	trace.views = [[0, 0], [35, 15], [90, 0], [180, 0]].map(([yaw, elevation]) => ({ yaw, elevation, polygons: attempt(() => CMP.sculptViewPolygons(recipe, { yaw, elevation })) }));
	if (next) {
		const polygons = attempt(() => CMP.sculptViewPolygons(next, { yaw: 0, elevation: 0 }));
		if (polygons.ok) {
			const image = silhouettePicture(polygons.ok);
			trace.reference = {
				image: { width: image.width, height: image.height, data: Uint8Array.from(image.data) },
				mask: attempt(() => CMP.referenceMask(image)),
				outline: attempt(() => CMP.measureReferenceOutline(image)),
				compare: attempt(() => CMP.compareSculptToReference(recipe, image, { yaw: 0 })),
				best: attempt(() => CMP.bestViewForReference(recipe, image)),
			};
		}
	}
	return trace;
}

function runCase(c, n, cases) {
	const row = { id: c.id, set: c.set };
	full = c.trace === true || (traceEvery > 0 && n % traceEvery === 0);
	const { recipe: input, edits } = c.input;
	let result;
	if (edits !== undefined) {
		row.patch = R.patchSculptRecipe(input, edits);
		result = row.patchKeeping = P.patchSculptRecipeKeeping(input, edits);
	} else {
		row.normalize = R.normalizeSculptRecipe(input);
		result = row.keeping = P.normalizeSculptRecipeKeeping(input);
	}
	const refusal = (r) => ({ path: RP.sculptRefusalPath(r.path), example: EX.sculptRefusalExample(r.example) });
	row.refusals = { result: result.ok ? null : refusal(result), skipped: (result.skipped ?? []).map(refusal) };
	if (!result.ok) return row;
	const recipe = result.recipe;
	row.box = { bounds: R.sculptBounds(recipe), standing: R.sculptStandingBox(recipe), ...(c.stored ? { stored: c.stored } : {}) };
	row.report = { build: REP.sculptBuildReport(recipe), build120: REP.sculptBuildReport(recipe, 120), surface: REP.sculptSurfaceReport(recipe) };
	const parts = R.expandSculptParts(recipe);
	row.expand = parts;
	const built = warned(() => attempt(() => G.buildSculptGroup(recipe)));
	row.warnings = built.warnings;
	if (built.value.threw !== undefined) row.groupThrew = built.value.threw;
	else {
		const group = built.value.ok;
		row.group = group.children.map((mesh) => meshData(mesh, parts));
		const box = new THREE.Box3().setFromObject(group);
		row.thumb = { box: box.isEmpty() ? null : { min: box.min.toArray(), max: box.max.toArray() } };
		row.thumb.camera = TH.sculptThumbCamera(row.thumb.box);
		G.disposeSculptGroup(group);
	}
	if (full) {
		const nextCase = cases.slice(n + 1).find((other) => other.input.edits === undefined);
		const next = nextCase ? R.normalizeSculptRecipe(nextCase.input.recipe) : null;
		row.trace = traceCase(recipe, parts, next?.ok ? next.recipe : null);
	}
	return row;
}

const cases = readFileSync(casesFile, "utf8").split("\n").filter(Boolean).map((line) => JSON.parse(line));
mkdirSync(join(out, "cases"), { recursive: true });
const index = [], started = Date.now();
let errors = 0;
const save = (id, value) => {
	const w = writer();
	const json = JSON.stringify(w.value(value));
	writeFileSync(join(out, "cases", `${id}.json`), json);
	const bin = w.bin();
	if (bin.length) writeFileSync(join(out, "cases", `${id}.bin`), bin);
	return json.length + bin.length;
};
let bytes = 0;
if (shard === 0) {
	const items = {};
	for (const name of SC.SCATTER_ITEMS ?? (await load("src/sculpt-scatter-shape.js")).SCATTER_ITEMS) {
		const item = SI.scatterItem(name);
		full = true;
		items[name] = { stand: item.stand, tilt: item.tilt, cover: item.cover, points: item.points, geometry: geometryData(item.geometry), boundingBox: { min: item.geometry.boundingBox.min.toArray(), max: item.geometry.boundingBox.max.toArray() } };
	}
	bytes += save("scatter-items", { id: "scatter-items", set: "items", items });
	index.push({ id: "scatter-items" });
}
cases.forEach((c, n) => {
	if (n % shards !== shard || (only && !only.has(c.id))) return;
	let row;
	try { row = runCase(c, n, cases); } catch (error) { errors += 1; row = { id: c.id, set: c.set, oracleThrew: String(error?.stack ?? error) }; }
	bytes += save(c.id, row);
	index.push({ id: c.id });
});
writeFileSync(join(out, `index-${shard}.json`), JSON.stringify(index));
console.log(JSON.stringify({ cases: index.length, errors, bytes, ms: Date.now() - started }));
