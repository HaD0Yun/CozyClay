import { Box3, Vector3 } from "three";

const round = n => Math.round(n * 10000) / 10000;
const vector = v => v.toArray().map(round);

// Use geometry at the shot's time, not the editor pivot. The pivot of a
// procedural actor can stay at the origin throughout an entire flight.
function measure(root, camera) {
	const box = new Box3(), part = new Box3();
	root.traverseVisible(node => {
		if (!node.geometry || node.userData.beautyOnly || !node.layers.test(camera.layers) || node.material?.visible === false) return;
		const shape = node.isInstancedMesh || node.isSkinnedMesh ? node : node.geometry;
		if (!shape.boundingBox || shape === node || shape.attributes.position?.version) shape.computeBoundingBox();
		if (shape.boundingBox) box.union(part.copy(shape.boundingBox).applyMatrix4(node.matrixWorld));
	});
	if (box.isEmpty()) return { state: "empty" };
	const center = box.getCenter(new Vector3());
	const depth = -center.clone().applyMatrix4(camera.matrixWorldInverse).z;
	const p = center.clone().project(camera);
	const screen = depth > 0 ? [round((p.x + 1) / 2), round((1 - p.y) / 2)] : null;
	const inFrame = depth >= camera.near && depth <= camera.far && Math.abs(p.x) <= 1 && Math.abs(p.y) <= 1;
	return { center: vector(center), size: vector(box.getSize(new Vector3())), screen, depth: round(depth), centerInFrame: inFrame };
}

// A moving subject and its trail can share one root but have very different
// bounds. Prefer an exact root match, even if its name contains slashes.
function lookup(key, rows, names, lowerNames) {
	const path = [];
	let name = key;
	while (name) {
		const row = rows.get(name) ?? rows.get(names.get(name)) ?? rows.get(lowerNames.get(name.toLowerCase()));
		if (row) return { row, path };
		const slash = name.lastIndexOf("/");
		if (slash < 0) break;
		path.unshift(name.slice(slash + 1));
		name = name.slice(0, slash);
	}
	return { path };
}

// Resolve the animated children at each sample. Never traverse the entire
// city to locate one source mesh. Fall back to the picker for editor props.
export function shotInspector(view, ids) {
	const rows = new Map(view.sceneObjects.map(row => [row.id, row]));
	const names = new Map();
	const lowerNames = new Map();
	const register = (alias, id) => {
		if (!alias) return;
		if (!names.has(alias)) names.set(alias, id);
		const low = alias.toLowerCase();
		if (!lowerNames.has(low)) lowerNames.set(low, id);
	};
	for (const row of view.source.identities.roots) {
		register(row.name, row.id);
		if (row.id.startsWith("three-id:")) register(row.id.slice("three-id:".length), row.id);
	}
	for (const row of view.sceneObjects) {
		register(row.name, row.id);
		if (row.id.startsWith("three-id:")) register(row.id.slice("three-id:".length), row.id);
	}
	const targets = ids.map(key => ({ key, ...lookup(key, rows, names, lowerNames) }));
	return (scene, camera) => ({
		camera: { position: vector(camera.position), direction: vector(camera.getWorldDirection(new Vector3())), fov: round(camera.fov) },
		objects: targets.map(({ key, row, path }) => {
			if (!row) return { id: key, state: "missing" };
			const target = { id: row.id, ...(path.length && { path: path.join("/") }) };
			let node = view.source.instances.rootFor(row.id);
			if (!node && !row.hidden) scene.traverseVisible(n => { if (n.userData.sceneObjectId === row.id) node = n; });
			if (row.hidden || !node) return { ...target, state: "hidden" };
			for (const part of path) {
				node = /^\d+$/.test(part) ? node.children[Number(part)] : node.children.find(child => part && child.name === part);
				if (!node) return { ...target, state: "missing" };
			}
			for (let p = node; p; p = p.parent) if (!p.visible) return { ...target, state: "hidden" };
			return { ...target, ...measure(node, camera) };
		}),
	});
}
