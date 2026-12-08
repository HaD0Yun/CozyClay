#!/usr/bin/env node
// Traces of the shared base every lane builds on (crates/cc-shape src/buffer.rs, matrix.rs, noise.rs): the JS
// original's sculpt-matrix.js, sculpt-noise.js and the three.js geometry and matrix operations the shape maker
// calls, on generated inputs (a fixed seed; no recorded input is needed for these pure functions).
//   node base.mjs --root <tree> --out <dir>
// Writes <out>/cases/{matrix,noise,buffer}.json (+ .bin) and <out>/index-0.json, in oracle.mjs's forms.
import { mkdirSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { encode } from "../js-value.mjs";

const argv = process.argv.slice(2), opt = (n, d = null) => { const i = argv.indexOf(n); return i < 0 ? d : argv[i + 1]; };
const root = resolve(opt("--root", ".")), out = opt("--out");
if (!out) { console.error("usage: node base.mjs --root <tree> --out <dir>"); process.exit(2); }
const load = (path) => import(pathToFileURL(join(root, path)).href);
const [THREE, M, N, U] = await Promise.all([load("node_modules/three/build/three.module.js"), load("src/sculpt-matrix.js"), load("src/sculpt-noise.js"), load("node_modules/three/examples/jsm/utils/BufferGeometryUtils.js")]);

let state = 12345;
const random = () => { state = (Math.imul(state, 1103515245) + 12345) >>> 0; return state / 4294967296; };
const between = (lo, hi) => lo + (hi - lo) * random();
const vec = (lo, hi) => [between(lo, hi), between(lo, hi), between(lo, hi)];

function save(id, value) {
	const chunks = [];
	let size = 0;
	const typed = (array, tag) => { const bytes = Buffer.from(array.buffer, array.byteOffset, array.byteLength); const at = size; chunks.push(Buffer.from(bytes)); size += bytes.length; return { $: tag, bin: [at, array.length] }; };
	writeFileSync(join(out, "cases", `${id}.json`), JSON.stringify(encode(value, { typed, shared: false })));
	if (size) writeFileSync(join(out, "cases", `${id}.bin`), Buffer.concat(chunks, size));
}
const plain = (g) => ({ attributes: Object.fromEntries(Object.entries(g.attributes).map(([k, a]) => [k, { size: a.itemSize, normalized: a.normalized === true, array: Float32Array.from(a.array) }])), index: g.index ? Uint32Array.from(g.index.array) : null, groups: g.groups.map((x) => ({ ...x })), drawRange: { start: g.drawRange.start, count: Number.isFinite(g.drawRange.count) ? g.drawRange.count : null } });

mkdirSync(join(out, "cases"), { recursive: true });

// sculpt-matrix.js
const matrix = [];
for (let i = 0; i < 200; i += 1) {
	const position = vec(-3, 3), rotation = i % 7 === 0 ? [0, 0, 0] : vec(-180, 180), scale = i % 3 === 0 ? 1 : between(0.2, 2);
	const m = M.composeMatrix(position, rotation, scale), n = M.composeMatrix(vec(-1, 1), vec(-90, 90));
	const point = vec(-2, 2);
	matrix.push({ position, rotation, scale, compose: m, multiply: M.multiply(m, n), n, point, apply: M.applyMatrix(m, point), invertRigid: M.invertRigid(n), reflectX: M.reflectX(m) });
}
matrix.push({ identity: M.IDENTITY, notArray: M.composeMatrix([1, 2, 3], null) });
save("matrix", { id: "matrix", rows: matrix });

// sculpt-noise.js
const ids = ["a", "rail", "leg_1", "leg_1.mirror", "Z9-x", "x".repeat(40), "bush.mirror", "0"];
const seeds = [0, 1, 7, -3, 2147483647, 123456789, "pebbles", "a b c", "seed-1"];
const noise = { partSeed: [], random: [], fbm: [] };
for (const id of ids) for (const seed of seeds) for (const stream of [0, 1, 7]) noise.partSeed.push({ id, seed, stream, out: N.partSeed({ id }, seed, stream) });
for (const seed of [0, 1, 4294967295, 2654435769, 42]) { const r = N.seededRandom(seed); noise.random.push({ seed, out: Array.from({ length: 64 }, r) }); }
for (let i = 0; i < 500; i += 1) { const [x, y, z] = vec(-40, 80), seed = Math.floor(between(0, 4294967296)); noise.fbm.push({ x, y, z, seed, out: N.fbm3(x, y, z, seed) }); }
save("noise", { id: "noise", ...noise });

// three.js BufferGeometry and Matrix4 operations
const shapes = () => [new THREE.SphereGeometry(1, 12, 8), new THREE.BoxGeometry(1, 2, 3), new THREE.CylinderGeometry(0.5, 1, 2, 9, 2), new THREE.TorusGeometry(1, 0.3, 6, 10), new THREE.SphereGeometry(0.5, 7, 5).toNonIndexed()];
const buffer = [];
shapes().forEach((g, k) => {
	for (let i = 0; i < 6; i += 1) {
		const m = new THREE.Matrix4().compose(new THREE.Vector3(...vec(-2, 2)), new THREE.Quaternion().setFromEuler(new THREE.Euler(...vec(-3, 3))), new THREE.Vector3(...(i % 2 ? [between(-2, 2), between(0.1, 2), between(0.1, 2)] : [1, 1, 1])));
		const p = new THREE.Matrix4().fromArray(M.composeMatrix(vec(-1, 1), vec(-90, 90)));
		const row = { shape: k, input: plain(g), matrix: Array.from(m.elements), other: Array.from(p.elements) };
		row.applyMatrix4 = plain(g.clone().applyMatrix4(m));
		const s = vec(0.2, 2), t = vec(-1, 1);
		row.scaleBy = s; row.scale = plain(g.clone().scale(...s));
		row.translateBy = t; row.translate = plain(g.clone().translate(...t));
		const fresh = g.clone(); fresh.deleteAttribute("normal"); fresh.computeVertexNormals(); row.normalsFresh = plain(fresh);
		const again = g.clone().applyMatrix4(m); again.computeVertexNormals(); row.normalsAgain = plain(again);
		row.nonIndexed = plain(g.index ? g.toNonIndexed() : g);
		row.merged = plain(U.mergeGeometries([g.clone(), g.clone().applyMatrix4(m)]));
		row.invert = Array.from(m.clone().invert().elements);
		row.premultiply = Array.from(m.clone().premultiply(p).elements);
		row.multiply = Array.from(new THREE.Matrix4().multiplyMatrices(m, p).elements);
		const box = g.clone().applyMatrix4(m); box.computeBoundingBox();
		row.boundingBox = { min: box.boundingBox.min.toArray(), max: box.boundingBox.max.toArray() };
		buffer.push(row);
	}
});
save("buffer", { id: "buffer", rows: buffer });
writeFileSync(join(out, "index-0.json"), JSON.stringify([{ id: "matrix" }, { id: "noise" }, { id: "buffer" }]));
console.log(JSON.stringify({ matrix: matrix.length, partSeed: noise.partSeed.length, random: noise.random.length, fbm: noise.fbm.length, buffer: buffer.length }));
