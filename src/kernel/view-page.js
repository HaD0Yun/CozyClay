// What the page shows around its viewport, read the way the screen oracle reads it (native/kernel/tools/oracle/screen
// page.js SETUP and STATE: the same fields and shapes), so the kernel's viewport session can open on the page by
// itself under the switch. Reads only the page's own QA hooks (window.__cozyclay, __cozyclayProject, __gizmoHandles,
// __sceneHistory); changes nothing.

const camera = cam => cam ? ({
	type: cam.type, position: cam.position.toArray(), quaternion: cam.quaternion.toArray(), up: cam.up.toArray(),
	world: Array.from(cam.matrixWorld.elements), projection: Array.from(cam.projectionMatrix.elements),
	fov: cam.fov ?? null, aspect: cam.aspect ?? null, near: cam.near, far: cam.far, zoom: cam.zoom,
	left: cam.left ?? null, right: cam.right ?? null, top: cam.top ?? null, bottom: cam.bottom ?? null,
	viewOffset: cam.view && cam.view.enabled ? { fullWidth: cam.view.fullWidth, fullHeight: cam.view.fullHeight, offsetX: cam.view.offsetX, offsetY: cam.view.offsetY, width: cam.view.width, height: cam.view.height } : null,
}) : null;

const rect = el => { if (!el) return null; const b = el.getBoundingClientRect(); return [b.x, b.y, b.width, b.height]; };
const byAxis = (a, b) => (a.axis < b.axis ? -1 : a.axis > b.axis ? 1 : 0);

/** The page's hooks are up (a project is open and the editor camera exists). */
export const pageReady = () => Boolean(globalThis.__cozyclay?.editorCam && globalThis.__cozyclayProject);

/** Viewport setup: window, canvas and pane rectangles, pixel ratio, layout (page.js SETUP). */
export function readSetup() {
	const c = globalThis.__cozyclay, canvas = document.querySelector("canvas[data-engine]");
	return { window: [innerWidth, innerHeight], dpr: devicePixelRatio, canvas: rect(canvas), buffer: canvas ? [canvas.width, canvas.height] : null,
		mainPane: rect(c.mainPane), insetPane: rect(c.insetPane), lookThroughShot: Boolean(c.lookThroughShot), frameCount: c.frameCount };
}

/** The active scene of the page's document, as the project file writes it. */
export async function readDoc() {
	const text = await globalThis.__cozyclayProject.export("Oracle");
	const doc = typeof text === "string" ? JSON.parse(text) : text;
	const scenes = doc.scenes ?? doc.scenesDocument;
	const scene = scenes.scenes.find(s => s.id === scenes.activeSceneId) ?? scenes.scenes[0];
	return { activeSceneId: scenes.activeSceneId, scene };
}

/** Cameras, selection, handles, frame, history, document (page.js STATE). */
export async function readState() {
	const c = globalThis.__cozyclay;
	const selection = [...document.querySelectorAll("[role=treeitem][aria-selected=true]")].map(e => e.dataset.nodeId).sort();
	const handles = (globalThis.__gizmoHandles?.() ?? []).map(h => ({ axis: h.axis, x: h.x, y: h.y })).sort(byAxis);
	const charHandles = (globalThis.__characterGizmoHandles?.() ?? []).map(h => ({ axis: h.axis, x: h.x, y: h.y })).sort(byAxis);
	return {
		cameras: { editor: camera(c.editorCam), active: camera(c.activeCam), shot: camera(c.shotCam), plan: camera(c.planCam) },
		activeIs: c.activeCam === c.editorCam ? "editor" : c.activeCam === c.shotCam ? "shot" : c.activeCam === c.poserCam ? "poser" : "other",
		lookThroughShot: Boolean(c.lookThroughShot), frame: c.tlFrame, playing: Boolean(c.playing),
		selection, handles, charHandles, pathPointIndex: c.pathPointIndex ?? null, objectPathOwnerId: c.objectPathOwnerId ?? null,
		history: globalThis.__sceneHistory ? globalThis.__sceneHistory() : null,
		pointerLocked: Boolean(document.pointerLockElement), cursor: document.querySelector("canvas[data-engine]")?.style.cursor ?? "",
		doc: await readDoc(),
	};
}
