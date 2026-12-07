// A top the records put exactly at a rest reach (0.9 m sitting, 1.2 m lying: src/box-person-path.js REST_REACH):
// does a figure given no height rest on it? The base's page (drawn meshes, src/box-person-probe.js setView over a
// three.js scene built as the page builds it) beside the kernel (the WASM module the page loads, `page.measure`),
// over boxes of many sides whose top is at the reach, two millimetres under it and two millimetres over it.
//   node native/kernel/crates/cc-measure/tools/reach-edge.mjs
import * as THREE from "three";

const root = new URL("../../../../../", import.meta.url);
const imp = path => import(new URL(path, root).href);
const { restHeight } = await imp("src/box-person-path.js");
const { setView } = await imp("src/box-person-probe.js");
const { buildSculptGroup } = await imp("src/sculpt-geometry.js");
const { loadKernelWasm, kernelResult } = await imp("src/kernel/kernel-wasm.js");
const { measuredDocument } = await imp("src/kernel/kernel-probe.js");
const kernel = await loadKernelWasm(), DEG = Math.PI / 180;

function stageOf(objects) {
	const scene = new THREE.Scene(), material = new THREE.MeshBasicMaterial();
	for (const o of objects) {
		const group = new THREE.Group();
		group.userData.sceneObjectId = o.id;
		group.position.set(o.x, o.y ?? 0, o.z);
		group.rotation.set(0, o.rot * DEG, 0);
		group.add(buildSculptGroup(o.recipe, { materialFor: () => material }));
		scene.add(group);
	}
	scene.updateMatrixWorld(true);
	return scene;
}
const round3 = v => Math.round(v * 1000) / 1000;
// a record as the scene language writes a box (CONTRACT.md 6.3): sizes and the part's middle rounded to 0.001
const box = (w, h, d, y, rot) => ({ id: "sculpt-1", name: "seat", renderer: "sculpt", x: 0, y, z: 0, rot, rotX: 0, rotZ: 0, scaleX: 1, scaleY: 1, scaleZ: 1, path: null, color: "#c2c6c8", parent: null, attach: null, hidden: false,
	recipe: { version: 1, parts: [{ id: "b1", shape: "box", size: [w, h, d], position: [0, round3(h / 2), 0], rotation: [0, 0, 0], color: "#c2c6c8", roundness: 0.1 }] } });

const sides = [0.5, 0.6, 0.8, 1, 1.2, 1.5, 2, 2.4, 3], turns = [0, 30, 90];
const rows = [];
// the box on the floor, and lower boxes lifted so that y + h is the reach (y + h: sums that are not exact in binary;
// heights of whole even millimetres, so the part's middle, which the language rounds to 0.001, is exact)
const SPLITS = { sit: [[0.9, 0], [0.45, 0.45], [0.3, 0.6], [0.1, 0.8]], lie: [[1.2, 0], [0.6, 0.6], [0.4, 0.8], [0.2, 1]] };
for (const [posture, reach] of [["sit", 0.9], ["lie", 1.2]]) for (const off of [-0.002, 0, 0.002]) {
	const tally = { posture, top: round3(reach + off), boxes: 0, base: 0, kernel: 0, both: 0 };
	// a lying figure's box runs 1.7 m ahead of its pin: asked from 0.85 m behind the middle, it lies centred
	const z = posture === "lie" ? -0.85 : 0;
	for (const [height, y] of SPLITS[posture]) for (const w of sides) for (const d of sides) for (const rot of turns) {
		const h = round3(height + off), objects = [box(w, h, d, y, rot)];
		const base = restHeight({ posture, x: 0, z, heading: 0, scale: 1, set: setView(stageOf(objects), objects) });
		const ours = kernelResult(kernel.call({ method: "page.measure", params: { document: measuredDocument({ objects }), ask: "rest", posture, x: 0, z, heading: 0, scale: 1 } }));
		tally.boxes++; if (base.on) tally.base++; if (ours.on) tally.kernel++; if (Boolean(base.on) === Boolean(ours.on)) tally.both++;
	}
	rows.push(tally);
	console.log(`${posture}, top ${tally.top} m (reach ${reach}): ${tally.boxes} boxes; rested on by the base's page ${tally.base}, by the kernel ${tally.kernel}; the two agree on ${tally.both}`);
}
