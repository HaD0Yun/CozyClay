// Session UI belongs to the local scene slot, never to a portable project.
const key = "cozyclay.pane-view.v1";
const point = value => [value?.x, value?.y, value?.z].every(Number.isFinite);

// The pose the app gave the view (EditorCamSeed) stays on its camera: a view that still has it was not moved by the user.
export function markAuto(camera) {
	camera.userData.autoPose = { position: camera.position.clone(), quaternion: camera.quaternion.clone() };
}
export function isAuto(camera) {
	const pose = camera.userData.autoPose;
	return !!pose && camera.position.distanceTo(pose.position) < 1e-4 && 1 - Math.abs(camera.quaternion.dot(pose.quaternion)) < 1e-8;
}

export function readPaneView(storage, scene) {
	try {
		const view = JSON.parse(storage.getItem(key));
		if (!view || view.sceneId !== scene.id || !Number.isSafeInteger(view.frame) || view.frame < 0 ||
			!point(view.position) || !point(view.target)) return null;
		return {
			sceneId: scene.id, position: view.position, target: view.target,
			frame: Math.min(view.frame, (scene.shotDocument?.frameCount || 240) - 1),
			lookThroughShot: view.lookThroughShot === true, auto: view.auto === true,
		};
	} catch { return null; }
}

/** Where the user is in the scene now: the frame, and the big view's place and target. */
export function paneView(view, frame) {
	const camera = view?.editorCamRef.current;
	if (!camera || !view.activeSceneId) return null;
	const position = camera.position.clone(), target = camera.getWorldDirection(position.clone()).add(position);
	return { sceneId: view.activeSceneId, frame, position, target, lookThroughShot: view.lookThroughShot, auto: isAuto(camera) };
}

export function rememberPaneView(storage, view) {
	if (!view) return;
	try { storage.setItem(key, JSON.stringify(view)); }
	catch { /* Losing the working view must not prevent saving a project. */ }
}
