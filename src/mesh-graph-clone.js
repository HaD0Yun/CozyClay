/**
 * Clone a cached mesh graph (a loaded GLB/OBJ/FBX) into one instance on the set.
 *
 * A plain deep `Object3D.clone(true)` keeps a SkinnedMesh bound to the
 * skeleton of the cached source, so a skinned model can follow the wrong
 * bones. Graphs that hold a SkinnedMesh are cloned with three's
 * SkeletonUtils instead; every other graph keeps the cheap deep clone.
 *
 * Both clones share materials with the cache, so each instance gets its own
 * copies (marked `instanceOwned`, disposed with the instance): a per-object
 * write such as `object.opacity` must not leak into other copies.
 */
import { clone as cloneSkeleton } from "three/examples/jsm/utils/SkeletonUtils.js";

export function graphHasSkinnedMesh(root) {
	if (!root || typeof root.traverse !== "function") return false;
	let found = false;
	root.traverse((node) => {
		if (node.isSkinnedMesh) found = true;
	});
	return found;
}

export function cloneMeshGraph(source) {
	if (!source) return source;
	const root = graphHasSkinnedMesh(source) ? cloneSkeleton(source) : source.clone(true);
	const copies = new Map();
	const own = (material) => {
		if (!copies.has(material)) copies.set(material, material.clone());
		return copies.get(material);
	};
	root.traverse((node) => {
		if (!node.isMesh || !node.material) return;
		node.material = Array.isArray(node.material) ? node.material.map(own) : own(node.material);
		node.userData.instanceOwned = true;
	});
	return root;
}
