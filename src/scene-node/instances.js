import { Box3, Vector3 } from "three";
import { clone } from "three/addons/utils/SkeletonUtils.js";

// A duplicate has its own Studio transform and skeleton, but reads the
// source's animation. Never evaluate the whole scene twice for a copy.
function copyTree(original) {
	const content = clone(original);
	const pairs = [];
	function pair(a, b) {
		pairs.push([a, b]);
		if (a.isInstancedMesh) {
			b.instanceMatrix = a.instanceMatrix;
			b.instanceColor = a.instanceColor;
		}
		if (a.morphTargetInfluences) b.morphTargetInfluences = a.morphTargetInfluences;
		if (Object.hasOwn(a, "raycast")) b.raycast = a.raycast;
		a.children.forEach((child, index) => pair(child, b.children[index]));
	}
	pair(original, content);
	function sync() {
		for (const [a, b] of pairs) {
			b.visible = a.visible;
			b.position.copy(a.position);
			b.quaternion.copy(a.quaternion);
			b.scale.copy(a.scale);
			if (!a.matrixAutoUpdate) {
				b.matrix.copy(a.matrix);
				b.matrixWorldNeedsUpdate = true;
			}
			if (a.isInstancedMesh) b.count = a.count;
		}
	}
	return { content, sync };
}

export function createInstances(bindings) {
	const mounted = new Map();
	function bindingFor(object) {
		return object.renderer === "empty" && bindings.get(object.sourceRoot ?? object.id);
	}
	function instance(binding, id) {
		const entry = id === binding.record.id ? { content: binding.content } : copyTree(binding.content);
		return {
			content: entry.content,
			mount() {
				mounted.set(id, entry);
				entry.sync?.();
				return () => { if (mounted.get(id) === entry) mounted.delete(id); };
			},
		};
	}
	function duplicateFields(object, objects) {
		const binding = bindingFor(object);
		if (!binding) return;
		const names = new Set(objects.map(item => item.name));
		let name = object.name;
		for (let n = 2; names.has(name); n++) name = object.name + " " + n;
		return { sourceRoot: binding.record.id, name };
	}
	function boxOf(id) {
		const root = mounted.get(id)?.content;
		if (!root) return;
		root.updateWorldMatrix(true, true);
		const box = new Box3().setFromObject(root);
		return box.isEmpty() ? undefined : box;
	}
	function bounds(id) {
		const box = boxOf(id);
		if (!box) return;
		const center = box.getCenter(new Vector3()), size = box.getSize(new Vector3());
		return { center, reach: Math.max(size.x, size.y, size.z, 0.5) * 0.65 };
	}
	function sync() {
		for (const entry of mounted.values()) entry.sync?.();
	}
	function traverseVisible(visit) {
		for (const { content } of mounted.values()) {
			let parent = content.parent;
			while (parent?.visible) parent = parent.parent;
			if (!parent) content.traverseVisible(visit);
		}
	}
	// Paths start at the authored root, below the editor's pivot offset.
	const rootFor = id => mounted.get(id)?.content.children[0];
	/** Whether the module's code has the object away from its own place on this frame. */
	function movedByCode(id) {
		const content = mounted.get(id)?.content;
		return !!content && content.children[0].position.distanceTo(new Vector3().copy(content.position).negate()) > 0.01;
	}
	const contents = () => [...mounted.values()].map(({ content }) => content);
	return { contents, movedByCode, bindingFor, instance, duplicateFields, boxOf, bounds, sync, rootFor, traverseVisible };
}
