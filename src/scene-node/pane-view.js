// Session UI belongs to the local scene slot, never to a portable project.
const key = "cozyclay.pane-view.v1";
const point = value => [value?.x, value?.y, value?.z].every(Number.isFinite);

export function readPaneView(storage, scene) {
	try {
		const view = JSON.parse(storage.getItem(key));
		if (!view || view.sceneId !== scene.id || !Number.isSafeInteger(view.frame) || view.frame < 0 ||
			!point(view.position) || !point(view.target)) return null;
		return {
			sceneId: scene.id, position: view.position, target: view.target,
			frame: Math.min(view.frame, (scene.shotDocument?.frameCount || 240) - 1),
			lookThroughShot: view.lookThroughShot === true,
		};
	} catch { return null; }
}

export function rememberPaneView(storage, view, frame) {
	const camera = view?.editorCamRef.current;
	if (!camera || !view.activeSceneId) return;
	const position = camera.position;
	const target = camera.getWorldDirection(position.clone()).add(position);
	try {
		storage.setItem(key, JSON.stringify({ sceneId: view.activeSceneId, frame, position, target, lookThroughShot: view.lookThroughShot }));
	} catch { /* Losing the working view must not prevent saving a project. */ }
}
