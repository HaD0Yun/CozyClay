/**
 * An imported model: the cached GLB cloned per instance, fitted to the
 * record's stored height and stood on y = 0. A grey box stands in while the
 * file loads (or if it is gone).
 */
import { useEffect, useMemo, useState } from "react";
import * as THREE from "three";
import { subscribeToMeshScene } from "./scene-mesh-cache.js";
import { cloneMeshGraph } from "./mesh-graph-clone.js";

/** The placeholder tint for a model that has not arrived: blockout grey. */
const MISSING_MESH = "#c2c6c8";

/** The parsed GLB for an `assetId`, or null while it loads (or forever, if
 * the blob is gone). The cached graph is the FILE's own pivot and materials;
 * each instance clones, then fits to the stored height. */
function useMeshScene(assetId) {
	const [loaded, setLoaded] = useState(null);
	useEffect(() => {
		setLoaded(null);
		if (!assetId) return undefined;
		return subscribeToMeshScene(assetId, (scene) => setLoaded({ assetId, scene }));
	}, [assetId]);
	// The id check hides the previous graph in the render before the effect runs.
	return assetId && loaded?.assetId === assetId ? loaded.scene : null;
}

const materialsOf = (mesh) => (Array.isArray(mesh.material) ? mesh.material : [mesh.material]);

/** Free the materials an instance made for itself; the cached ones stay. */
function disposeOwnedMaterials(root) {
	root?.traverse((node) => {
		if (!node.isMesh || !(node.userData.clayOwned || node.userData.instanceOwned)) return;
		for (const material of materialsOf(node)) material?.dispose?.();
	});
}

/**
 * Clone the cached graph, scale so its bbox height equals the stored
 * `object.height`, and sit the underside on y = 0. The import heuristic
 * already wrote that height — this pass must not re-guess it.
 *
 * Skinned graphs go through `cloneMeshGraph` so a Mixamo-as-statue keeps
 * its bind pose. Clay replaces materials on THIS clone only, so a second
 * instance of the same file can keep the textures from the disk. Every clone
 * owns its materials, so auto-color tints and opacity fades never leak.
 */
function instantiateMesh(source, object) {
	const root = cloneMeshGraph(source);
	const box = new THREE.Box3();
	const measure = () => {
		root.updateMatrixWorld(true);
		return box.setFromObject(root);
	};
	measure();
	const measuredHeight = box.max.y - box.min.y;
	if (Number.isFinite(object.height) && object.height > 0 && measuredHeight > 1e-8) {
		root.scale.multiplyScalar(object.height / measuredHeight);
	}
	measure();
	if (Number.isFinite(box.min.y)) root.position.y -= box.min.y;

	const make = () => new THREE.MeshStandardMaterial({
		color: object.autoColor || object.color || "#c4b8a8",
		roughness: 0.9,
		metalness: 0,
	});
	root.traverse((node) => {
		// The set has its own lights and cameras; the file's must not add to them.
		if (node.isLight || node.isCamera) {
			node.visible = false;
			return;
		}
		if (!node.isMesh) return;
		node.castShadow = true;
		node.receiveShadow = true;
		if (object.clay === true) {
			for (const material of materialsOf(node)) material?.dispose?.();
			node.material = Array.isArray(node.material) ? node.material.map(() => make()) : make();
			node.userData.clayOwned = true;
			return;
		}
		if (!object.autoColor || !node.material) return;
		// cloneMeshGraph already gave this instance its own materials.
		for (const material of materialsOf(node)) {
			if (material.color) material.color.set(object.autoColor);
		}
	});
	return root;
}

export function ImportedMesh({ object }) {
	const source = useMeshScene(object.assetId);
	// Keyed on the fields the copy reads, so moving the prop does not clone again.
	const root = useMemo(
		() => (source ? instantiateMesh(source, object) : null),
		[source, object.height, object.clay, object.autoColor, object.color],
	);
	useEffect(() => () => disposeOwnedMaterials(root), [root]);
	if (!root) {
		const width = object.footprint?.width ?? 1;
		const depth = object.footprint?.depth ?? 1;
		const height = object.height ?? 1;
		return (
			<mesh position={[0, height / 2, 0]} castShadow receiveShadow>
				<boxGeometry args={[width, height, depth]} />
				<meshStandardMaterial color={MISSING_MESH} roughness={0.92} metalness={0} />
			</mesh>
		);
	}
	return <primitive object={root} />;
}
