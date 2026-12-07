// The base's side of tests/from_data.rs, in Node: the page's set view (src/box-person-probe.js setView) holds only
// what the stage has drawn, so an object added in the same edit is not measured until the stage draws it, and the
// same records give different facts before and after a draw.
//   node native/kernel/crates/cc-measure/tools/base-limits.mjs
import { readFileSync } from "node:fs";
import * as THREE from "three";

const root = new URL("../../../../../", import.meta.url);
const imp = path => import(new URL(path, root).href);
const { boxPersonFacts } = await imp("src/box-person-path.js");
const { setView } = await imp("src/box-person-probe.js");
const { buildSculptGroup } = await imp("src/sculpt-geometry.js");
const DEG = Math.PI / 180;

function stageOf(objects) {
	const scene = new THREE.Scene(), material = new THREE.MeshBasicMaterial();
	for (const o of objects) {
		const group = new THREE.Group();
		group.userData.sceneObjectId = o.id;
		group.position.set(o.x, o.y ?? 0, o.z);
		group.rotation.set((o.rotX ?? 0) * DEG, o.rot * DEG, (o.rotZ ?? 0) * DEG);
		group.visible = !o.hidden;
		group.add(buildSculptGroup(o.recipe, { materialFor: () => material }));
		scene.add(group);
	}
	scene.updateMatrixWorld(true);
	return scene;
}

const project = JSON.parse(readFileSync(new URL("native/kernel/fixtures/05-overlap-gap.cclayproject", root), "utf8"));
const scene = project.scenes.scenes[0], characters = scene.stage.characters;
const bench = { id: "sculpt-new", name: "new bench", renderer: "sculpt", x: -1, y: 0, z: -1.2, rot: 0, rotX: 0, rotZ: 0, scaleX: 1, scaleY: 1, scaleZ: 1, path: null, color: "#c2c6c8", parent: null,
	recipe: { version: 1, parts: [{ id: "b1", shape: "box", size: [1.2, 0.45, 0.5], position: [0, 0.225, 0], rotation: [0, 0, 0], color: "#8a5a3c", roundness: 0.1 }] } };
const after = [...scene.objects, bench];
const about = facts => [...facts.values()].flat().filter(f => f.objectId === "sculpt-new").map(f => f.text);
const notYetDrawn = about(boxPersonFacts({ characters, objects: after, frameCount: 360, set: setView(stageOf(scene.objects), after) }));
const drawn = about(boxPersonFacts({ characters, objects: after, frameCount: 360, set: setView(stageOf(after), after) }));
console.log(`base, stage drawn before the edit: ${notYetDrawn.length} facts about the new bench`);
console.log(`base, stage drawn after the edit:  ${drawn.length} facts about the new bench: ${drawn.join(" | ")}`);
