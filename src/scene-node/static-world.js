import { Object3D } from "three";

const defaultBeforeRender = Object3D.prototype.onBeforeRender;
const defaultAfterRender = Object3D.prototype.onAfterRender;
const changed = (a, b) => {
	const x = a.elements, y = b.elements;
	for (let i = 0; i < 16; i++) if (x[i] !== y[i]) return true;
	return false;
};

/** A root with a custom render hook or skin can still update outside seek(). */
function canFreezeStaticRoot(root) {
	let safe = true;
	root.traverse(node => {
		if (node.isSkinnedMesh || node.updateMatrixWorld !== Object3D.prototype.updateMatrixWorld || node.onBeforeRender !== defaultBeforeRender || node.onAfterRender !== defaultAfterRender || node.userData?.staticWorld === false) safe = false;
	});
	return safe;
}

/**
 * Freeze one authored root after its first world update. The parent boundary is
 * kept live, so an editor transform can move the whole static subtree. Call
 * sync(true) after an imperative placement pass to detect that parent change.
 */
export function createStaticWorldController(root) {
	if (!root?.isObject3D || !canFreezeStaticRoot(root)) return null;
	const saved = [];
	let active = false, watchParent = true;
	let parentWorld;
	const originalUpdate = root.updateMatrixWorld;

	function freeze() {
		if (active) return;
		root.updateWorldMatrix(true, true, true);
		saved.length = 0;
		root.traverse(node => {
			saved.push([node, node.matrixWorldAutoUpdate, node.matrixAutoUpdate]);
			node.matrixWorldAutoUpdate = false;
			node.matrixAutoUpdate = false;
		});
		parentWorld = root.parent?.matrixWorld.clone() ?? null;
		root.userData.staticWorldFrozen = true;
		const child = root.children[0];
		if (child?.userData) child.userData.staticWorldFrozen = true;
		// The renderer still descends through every child when force=true. The
		// cached subtree is immutable, so stop at its root until the parent moves.
		root.updateMatrixWorld = () => { if (watchParent) sync(false); };
		active = true;
	}

	function setParentMutable(mutable) {
		watchParent = mutable !== false || root.parent?.matrixAutoUpdate !== false;
		if (active) root.updateMatrixWorld = () => { if (watchParent) sync(false); };
	}

	function thaw() {
		if (!active) return;
		root.updateMatrixWorld = originalUpdate;
		for (const [node, matrixWorldAutoUpdate, matrixAutoUpdate] of saved) {
			node.matrixWorldAutoUpdate = matrixWorldAutoUpdate;
			node.matrixAutoUpdate = matrixAutoUpdate;
		}
		delete root.userData.staticWorldFrozen;
		const child = root.children[0];
		if (child?.userData) delete child.userData.staticWorldFrozen;
		active = false;
	}

	function refresh() {
		thaw();
		root.updateWorldMatrix(true, true, true);
		freeze();
	}

	function sync(forceParents = false) {
		if (!active) return false;
		if (forceParents) root.updateWorldMatrix(true, false);
		const next = root.parent?.matrixWorld;
		if (!next || !parentWorld || changed(next, parentWorld)) {
			refresh();
			return true;
		}
		return false;
	}

	return {
		freeze,
		thaw,
		refresh,
		setParentMutable,
		sync,
		get active() { return active; },
	};
}
