// One cache per open file. Geometry explicitly shared by consecutive modules
// must survive a failed edit, a superseded import and the previous GPU frame.
export function sourceResources(pool) {
	const held = new Set();

	function geometry(key, build) {
		if (typeof key !== "string" || !key || typeof build !== "function") throw new TypeError("geometry needs a name and a factory");
		// Closed-over values are the author's part of the key. A code edit to
		// the builder itself always invalidates its output.
		const id = JSON.stringify([key, build.toString()]);
		let entry = pool.get(id);
		if (!entry) {
			const shape = build();
			if (!shape?.isBufferGeometry) throw new TypeError("geometry must build a THREE.BufferGeometry");
			entry = { id, shape, refs: 0 };
			pool.set(id, entry);
		}
		if (!held.has(entry)) { held.add(entry); entry.refs++; }
		return entry.shape;
	}

	function dispose(scene, bindings) {
		const resources = new Set();
		function collect(node) {
			if (node.isInstancedMesh) resources.add(node);
			if (node.geometry) resources.add(node.geometry);
			for (const material of [node.material].flat().filter(Boolean)) {
				if (resources.has(material)) continue;
				resources.add(material);
				for (const value of Object.values(material)) if (value?.isTexture) resources.add(value);
				for (const uniform of Object.values(material.uniforms ?? {})) if (uniform?.value?.isTexture) resources.add(uniform.value);
			}
		}
		if (scene) {
			if (scene.background?.isTexture) resources.add(scene.background);
			if (scene.environment?.isTexture) resources.add(scene.environment);
			scene.traverse(collect);
			for (const root of bindings.values()) root.content.traverse(collect);
		}
		for (const entry of held) {
			if (--entry.refs) resources.delete(entry.shape);
			else {
				pool.delete(entry.id);
				resources.add(entry.shape);
			}
		}
		held.clear();
		for (const resource of resources) resource.dispose?.();
	}
	return { geometry, dispose };
}
