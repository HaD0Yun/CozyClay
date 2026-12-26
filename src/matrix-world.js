/** Update one Object3D's world matrix without traversing its children.
 *
 * IK needs a parent bone's world transform before it can solve the next bone,
 * while the renderer or an explicit root refresh owns descendant traversal.
 * Keeping this step shallow avoids walking skinned meshes and helper objects
 * for every intermediate bone write.
 */
export function updateMatrixWorldShallow(object) {
	if (object) object.updateWorldMatrix(true, false);
	return object;
}

export function matrixWorldRoot(object) {
	let root = object;
	while (root?.parent?.isBone) root = root.parent;
	if (root?.parent && root.parent.type !== "Scene") root = root.parent;
	return root;
}

export function updateMatrixWorldRoot(object, rootObject = null) {
	(rootObject ?? matrixWorldRoot(object))?.updateMatrixWorld(true);
}
