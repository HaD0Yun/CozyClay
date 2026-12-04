// Box previs: the Studio's surfaceBelow for src/box-person-path.js, a ray straight down over the stage's objects as the
// stage draws them (characters and their looks are not objects). Browser only (three.js).
// installBoxPersonProbe(sceneOf) puts { restHeight, legFacts, standFact, surfaceBelow } on globalThis.__cozyclayBoxPerson,
// where the cast domain's root-path writers read it (they are also run as extracted source, so they take no imports).
import * as THREE from "three";
import { legFacts, pathFacts, restHeight, seatFact, standFact } from "./box-person-path.js";

const DOWN = new THREE.Vector3(0, -1, 0);

/** The object id a mesh draws for: the nearest group up its parents that names one, or null. */
function objectIdOf(node) {
	for (let at = node; at; at = at.parent) if (at.userData?.sceneObjectId) return at.userData.sceneObjectId;
	return null;
}

/** The visible meshes of the scene's objects. */
function objectMeshes(scene) {
	const meshes = [];
	scene?.traverseVisible?.(node => { if (node.isMesh && !node.isInstancedMesh && node.layers.isEnabled(0) && objectIdOf(node)) meshes.push(node); });
	return meshes;
}

export function installBoxPersonProbe(sceneOf) {
	const raycaster = new THREE.Raycaster();
	const surfaceBelow = (x, z, fromY) => {
		const scene = sceneOf();
		if (!scene) return null;
		scene.updateMatrixWorld?.();
		raycaster.set(new THREE.Vector3(x, fromY, z), DOWN);
		raycaster.far = fromY + 0.01;
		const hit = raycaster.intersectObjects(objectMeshes(scene), false)[0];
		return hit ? { y: hit.point.y, id: objectIdOf(hit.object) } : { y: 0, id: null };
	};
	globalThis.__cozyclayBoxPerson = { restHeight, legFacts, pathFacts, seatFact, standFact, surfaceBelow };
	return surfaceBelow;
}
