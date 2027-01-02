import { Box3, Vector3 } from "three";
import { moduleKey } from "./root-identity.js";

const round = n => Math.round(n * 10000) / 10000;
const vector = v => v.toArray().map(round);

// A single inspection can contain both a root and one of its descendants. Keep
// overlapping roots on one traversal so a mesh's bounds and world transform are read once.
function measureTargets(scene, camera, targetNodes) {
	const boxes = targetNodes.map(() => new Box3());
	const roots = new Map();
	const isAncestor = (ancestor, node) => {
		for (let parent = node?.parent; parent; parent = parent.parent) if (parent === ancestor) return true;
		return false;
	};
	const branches = new Set();
	for (const [index, node] of targetNodes.entries()) {
		if (!node) continue;
		const mask = 1 << index;
		roots.set(node, (roots.get(node) ?? 0) | mask);
		for (let parent = node; parent; parent = parent.parent) branches.add(parent);
	}
	const shapeBounds = new Map();
	const part = new Box3();
	const overlap = targetNodes.some((node, index) => node && (targetNodes.indexOf(node) !== index || targetNodes.some((other, otherIndex) => otherIndex !== index && isAncestor(node, other))));
	// Disjoint roots already have cheap native traversals. Avoid visiting the
	// complete scene when there is no duplicated subtree to combine.
	if (!overlap) {
		for (const [index, node] of targetNodes.entries()) if (node) node.traverseVisible(current => {
			if (!current.geometry || current.userData.beautyOnly || !current.layers.test(camera.layers) || current.material?.visible === false) return;
			const shape = current.isInstancedMesh || current.isSkinnedMesh ? current : current.geometry;
			let bounds = shapeBounds.get(shape);
			if (!bounds) {
				shape.computeBoundingBox();
				bounds = shape.boundingBox;
				shapeBounds.set(shape, bounds);
			}
			if (bounds) boxes[index].union(part.copy(bounds).applyMatrix4(current.matrixWorld));
		});
		return boxes;
	}
	const seenRoots = new Set();
	const visit = (node, activeMask) => {
		if (!node.visible) return;
		const directMask = roots.get(node) ?? 0;
		const selectedMask = activeMask | directMask;
		if (directMask) for (let bit = 0; bit < targetNodes.length; bit++) if (directMask & (1 << bit)) seenRoots.add(bit);
		if (selectedMask) {
			if (node.geometry && !node.userData.beautyOnly && node.layers.test(camera.layers) && node.material?.visible !== false) {
				const shape = node.isInstancedMesh || node.isSkinnedMesh ? node : node.geometry;
				let bounds = shapeBounds.get(shape);
				if (!bounds) {
					shape.computeBoundingBox();
					bounds = shape.boundingBox;
					shapeBounds.set(shape, bounds);
				}
				if (bounds) {
					part.copy(bounds).applyMatrix4(node.matrixWorld);
					for (let bit = 0; bit < targetNodes.length; bit++) if (selectedMask & (1 << bit)) boxes[bit].union(part);
				}
			}
			for (const child of node.children) visit(child, selectedMask);
			return;
		}
		if (!branches.has(node)) return;
		for (const child of node.children) visit(child, 0);
	};
	visit(scene, 0);
	for (const [index, node] of targetNodes.entries()) if (node && !seenRoots.has(index)) visit(node, 0);
	return boxes;
}

function measurement(box, camera, projection) {
	if (box.isEmpty()) return { state: "empty" };
	const center = box.getCenter(new Vector3());
	const viewCenter = center.clone().applyMatrix4(camera.matrixWorldInverse);
	const depth = -viewCenter.z;
	// The view-space center is already available for depth. Applying the
	// projection matrix here avoids Vector3.project() transforming it back from
	// world space a second time.
	const projected = viewCenter.applyMatrix4(projection);
	const screen = depth > 0 ? [round((projected.x + 1) / 2), round((1 - projected.y) / 2)] : null;
	const inFrame = depth >= camera.near && depth <= camera.far && Math.abs(projected.x) <= 1 && Math.abs(projected.y) <= 1;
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
	for (const row of [...(view.source?.identities.roots ?? []), ...view.sceneObjects]) {
		register(row.name, row.id);
		register(moduleKey(row.id), row.id);
	}
	const targets = ids.map(key => ({ key, ...lookup(key, rows, names, lowerNames) }));
	return (scene, camera) => {
		const resolved = targets.map(({ row, path }) => ({
			row, path, node: row && !row.hidden ? view.source?.instances.rootFor(row.id) ?? null : null,
			...(!row ? { state: "missing" } : row.hidden ? { state: "hidden" } : {}),
		}));
		const fallbackIds = new Set(resolved.filter(target => target.row && !target.node && !target.state).map(target => target.row.id));
		if (fallbackIds.size) {
			const fallback = new Map();
			scene.traverseVisible(n => {
				const id = n.userData.sceneObjectId;
				if (fallbackIds.has(id)) fallback.set(id, n);
			});
			for (const target of resolved) if (!target.node && target.row) target.node = fallback.get(target.row.id);
		}
		for (const target of resolved) {
			if (target.state) continue;
			if (!target.node) { target.state = "hidden"; continue; }
			for (const part of target.path) {
				target.node = /^\d+$/.test(part) ? target.node.children[Number(part)] : target.node.children.find(child => part && child.name === part);
				if (!target.node) { target.state = "missing"; break; }
			}
			if (target.state) continue;
			for (let parent = target.node; parent; parent = parent.parent) if (!parent.visible) { target.state = "hidden"; break; }
		}
		const boxes = measureTargets(scene, camera, resolved.map(target => target.state ? null : target.node));
		const projection = camera.projectionMatrix;
		return {
			camera: { position: vector(camera.position), direction: vector(camera.getWorldDirection(new Vector3())), fov: round(camera.fov) },
			objects: resolved.map(({ key, row, path, state }, index) => {
				const target = row ? { id: row.id, ...(path.length && { path: path.join("/") }) } : { id: key };
				if (state) return { ...target, state };
				return { ...target, ...measurement(boxes[index], camera, projection) };
			}),
		};
	};
}
