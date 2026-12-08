// Page-side readers of the pose oracle (one expression string each, evaluated in the Studio page through CDP). They
// read the page's own QA hooks (window.__cozyclay, __cozyclayProject, __ik*) and change nothing.

/** The active scene's cast rows as the project file saves them: pose, IK edits, take timing edit and fixes. */
export const DOC = `(async () => {
	const text = await window.__cozyclayProject.export("Oracle");
	const doc = typeof text === "string" ? JSON.parse(text) : text;
	const scenes = doc.scenes ?? doc.scenesDocument;
	const scene = scenes.scenes.find(s => s.id === scenes.activeSceneId) ?? scenes.scenes[0];
	return (scene.stage?.characters ?? []).map(c => ({ id: c.id, model: c.model, x: c.x, y: c.y, z: c.z, rot: c.rot, pose: c.pose ?? null,
		ikEdits: c.ikEdits ?? null, takeEdit: c.motionTake?.edit ?? null, takeBaked: c.motionTake?.baked ?? null, takeFrames: c.motionTake?.spec?.frames ?? null }));
})()`;

/** Every bone of every cast rig as the viewport shows it now: world matrix by bone name (first of a name). */
export const BONES = `(() => {
	const c = window.__cozyclay, out = {};
	for (const [id, rig] of Object.entries(c.rigs ?? {})) {
		if (!rig) continue;
		rig.updateMatrixWorld(true);
		const bones = {};
		rig.traverse(o => { if (o.isBone && !(o.name in bones)) bones[o.name] = Array.from(o.matrixWorld.elements); });
		out[id] = bones;
	}
	return out;
})()`;

/** The camera the main view draws through (the poser camera in Pose mode), as one string: still or moving. */
export const CAMERA_NOW = `(() => { const cam = window.__cozyclay?.activeCam; if (!cam) return null; cam.updateMatrixWorld(); return JSON.stringify([Array.from(cam.matrixWorld.elements), Array.from(cam.projectionMatrix.elements)]); })()`;

/** What the pose editor shows: the camera, mode, focus, frame, the active character, its handles, pins, and the undo history. */
export const EDITOR = `(() => {
	const c = window.__cozyclay;
	const handles = typeof window.__ikHandlePos === "function" && c.ikChains ? Object.fromEntries([...c.ikChains.keys()].map(k => { const p = window.__ikHandlePos(k); return [k, p ? [p.x, p.y, p.z] : null]; })) : null;
	const cam = c.activeCam;
	return { camera: cam ? { position: cam.position.toArray(), quaternion: cam.quaternion.toArray(), fov: cam.fov ?? null, zoom: cam.zoom } : null, ikMode: Boolean(c.ikMode), ikFocus: c.ikFocus ?? null, frame: c.tlFrame, frameCount: c.frameCount, playing: Boolean(c.playing),
		active: c.rigA ? Object.entries(c.rigs ?? {}).find(([, r]) => r === c.rigA)?.[0] ?? null : null, handles,
		rangePins: c.rangePins ?? null, rangePinResiduals: c.rangePinResiduals ?? null,
		history: window.__sceneHistory ? window.__sceneHistory() : null };
})()`;

/** On-screen positions of the IK controls of the active character, and the visible ones. */
export const CONTROLS = `(() => ({ positions: window.__ikControlScreenPositions ? window.__ikControlScreenPositions() : {}, visible: window.__ikVisibleControls ? window.__ikVisibleControls() : [] }))()`;
