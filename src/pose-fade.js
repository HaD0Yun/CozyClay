export const POSE_FADE_DEFAULT = 0.2;
export const POSE_FADE_STORAGE_KEY = "cozyclay.poseObjectOpacity";

export function readPoseFadeOpacity(storage = globalThis.localStorage) {
	const value = Number(storage?.getItem?.(POSE_FADE_STORAGE_KEY));
	return storage?.getItem?.(POSE_FADE_STORAGE_KEY) == null || !Number.isFinite(value)
		? POSE_FADE_DEFAULT
		: Math.min(1, Math.max(0, value));
}

export function writePoseFadeOpacity(value, storage = globalThis.localStorage) {
	try { storage?.setItem?.(POSE_FADE_STORAGE_KEY, String(value)); } catch { return; }
}

// Keyed by material: a material shared by several meshes is recorded once, so the restore is exact.
const originals = new WeakMap();
// The opacity a faded material was authored with: its own times its object's, without the working fade.
const authored = new WeakMap();
/** How see-through a material is in the scene as authored. Pose mode's working fade is an editing aid, not a property
    of the set: a pass that reports the scene (the depth plate, render-passes.js) reads this, not the opacity drawn. */
export const authoredOpacity = (material) => authored.get(material) ?? material?.opacity;
/** The meshes of the body being posed, which stay as they are inside an object that fades (keepSolid). */
const solid = new WeakSet();
const noRaycast = () => {};
// Keyed by mesh, not userData: R3F replaces an inline userData prop on re-render (#974).
const savedRaycasts = new WeakMap();

function materialsOf(mesh) {
	return Array.isArray(mesh.material) ? mesh.material : mesh.material ? [mesh.material] : [];
}

// Image captures in Pose mode want the set as authored: the working fade is lifted while this is set.
let fadeSuspended = false;
function suspendPoseFade(suspended) {
	fadeSuspended = suspended;
}

/** Runs `draw` with the working fade lifted. `sync` re-applies the fade to every prop; it runs
    again afterwards because a demand frame loop may not render another frame on its own. */
export function withPoseFadeLifted(sync, draw) {
	suspendPoseFade(true);
	sync?.();
	try {
		return draw();
	} finally {
		suspendPoseFade(false);
		sync?.();
	}
}

/** `fade` is Pose mode's working fade (null = off; a faded prop also stops catching clicks);
    `own` is the object's authored opacity (1 = solid). */
export function applyPoseFade(root, fade, own = 1) {
	const workingFade = fadeSuspended || fade == null || fade >= 1 ? 1 : fade;
	const opacity = workingFade * own;
	const faded = opacity < 1;
	const unpickable = workingFade < 1;
	root.traverse((node) => {
		if (!node.isMesh || solid.has(node)) return;
		for (const material of materialsOf(node)) {
			if (faded) {
				if (!originals.has(material)) {
					originals.set(material, { transparent: material.transparent, opacity: material.opacity, depthWrite: material.depthWrite });
				}
				authored.set(material, originals.get(material).opacity * own);
				const target = originals.get(material).opacity * opacity;
				if (material.opacity !== target || !material.transparent || material.depthWrite) {
					material.transparent = true;
					material.opacity = target;
					material.depthWrite = false;
					material.needsUpdate = true;
				}
			} else unfade(material);
		}
		if (unpickable && node.raycast !== noRaycast) {
			if (Object.hasOwn(node, "raycast")) savedRaycasts.set(node, node.raycast);
			node.raycast = noRaycast;
		} else if (!unpickable && node.raycast === noRaycast) {
			// Nothing saved means the prototype's method was in use: drop the own property.
			if (savedRaycasts.has(node)) node.raycast = savedRaycasts.get(node);
			else delete node.raycast;
			savedRaycasts.delete(node);
		}
	});
}

function unfade(material) {
	if (!originals.has(material)) return;
	Object.assign(material, originals.get(material));
	originals.delete(material);
	authored.delete(material);
	material.needsUpdate = true;
}

/** Leave the meshes of `body` out of the fade until the returned call. A material they share with something that does
    fade is theirs alone for that time. */
export function keepSolid(body, others) {
	const swapped = [], inside = new Set();
	body.traverse((node) => { if (node.isMesh) inside.add(node); });
	const outside = new Set();
	for (const root of others) root.traverse((node) => { if (node.isMesh && !inside.has(node)) for (const material of materialsOf(node)) outside.add(material); });
	for (const node of inside) {
		solid.add(node);
		if (!materialsOf(node).some((material) => outside.has(material))) {
			materialsOf(node).forEach(unfade); // it was faded while another body was posed
			continue;
		}
		const before = node.material, after = Array.isArray(before) ? before.map((material) => material.clone()) : before.clone();
		// a fade already on the shared material must not stay in its copy
		materialsOf(node).forEach((material, index) => { if (originals.has(material)) Object.assign(Array.isArray(after) ? after[index] : after, originals.get(material)); });
		node.material = after;
		swapped.push([node, before, after]);
	}
	return () => {
		for (const node of inside) solid.delete(node);
		for (const [node, before, after] of swapped) {
			if (node.material === after) node.material = before;
			for (const material of [after].flat()) material.dispose();
		}
	};
}
