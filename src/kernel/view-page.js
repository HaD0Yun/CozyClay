// What the page shows around its viewport, read the way the screen oracle reads it (native/kernel/tools/oracle/screen
// page.js SETUP and STATE: the same fields and shapes), so the kernel's viewport session opens on the page by itself.
// Reads only the page's own hooks (window.__cozyclay, __cozyclayProject, __sceneHistory) and the DOM; changes nothing.
// The viewport canvas is the one element `canvas[data-engine]`: the kernel's (view-canvas.js) when three.js is not
// mounted. The cameras are the session's own then: the state read here has none, and the session makes them.

const camera = cam => cam ? ({
	type: cam.type, position: cam.position.toArray(), quaternion: cam.quaternion.toArray(), up: cam.up.toArray(),
	world: Array.from(cam.matrixWorld.elements), projection: Array.from(cam.projectionMatrix.elements),
	fov: cam.fov ?? null, aspect: cam.aspect ?? null, near: cam.near, far: cam.far, zoom: cam.zoom,
	left: cam.left ?? null, right: cam.right ?? null, top: cam.top ?? null, bottom: cam.bottom ?? null,
	viewOffset: cam.view && cam.view.enabled ? { fullWidth: cam.view.fullWidth, fullHeight: cam.view.fullHeight, offsetX: cam.view.offsetX, offsetY: cam.view.offsetY, width: cam.view.width, height: cam.view.height } : null,
}) : null;

const rect = el => { if (!el) return null; const b = el.getBoundingClientRect(); return [b.x, b.y, b.width, b.height]; };
const byAxis = (a, b) => (a.axis < b.axis ? -1 : a.axis > b.axis ? 1 : 0);

/** The page's hooks are up: a project is open and its viewport panes exist. */
export const pageReady = () => Boolean(globalThis.__cozyclay?.mainPane && globalThis.__cozyclayProject && document.querySelector("canvas[data-engine]"));

/** Viewport setup: window, canvas and pane rectangles, pixel ratio, layout (page.js SETUP). */
export function readSetup() {
	const c = globalThis.__cozyclay, canvas = document.querySelector("canvas[data-engine]");
	return { window: [innerWidth, innerHeight], dpr: devicePixelRatio, canvas: rect(canvas), buffer: canvas ? [canvas.width, canvas.height] : null,
		mainPane: rect(c.mainPane), insetPane: rect(c.insetPane), lookThroughShot: Boolean(c.lookThroughShot), frameCount: c.frameCount };
}

/** The chrome over the canvas that viewport-visible-rect.js centres the editor's picture away from. */
export function readChrome() {
	const at = selector => rect(document.querySelector(selector));
	return { leftColumn: at(".studio-left-column"), rightColumn: at(".studio-right-column"), topbar: at(".topbar"), dock: at(".studio-dock-slot") };
}

/** The active scene of the page's document, as the project file writes it (without its embedded files: the save
 * serializer refuses a document whose record names a file that is gone, which the page still opens and draws). */
export async function readDoc() {
	const hook = globalThis.__cozyclayProject;
	const text = hook.document ? hook.document("Oracle") : await hook.export("Oracle");
	const doc = typeof text === "string" ? JSON.parse(text) : text;
	const scenes = doc.scenes ?? doc.scenesDocument;
	const scene = scenes.scenes.find(s => s.id === scenes.activeSceneId) ?? scenes.scenes[0];
	return { activeSceneId: scenes.activeSceneId, scene };
}

/** The hierarchy rows the panel shows selected. */
export const readSelection = () => [...document.querySelectorAll("[role=treeitem][aria-selected=true]")].map(e => e.dataset.nodeId).sort();

/** Cameras, selection, handles, frame, history, document (page.js STATE). */
export async function readState() {
	const c = globalThis.__cozyclay;
	const handles = (globalThis.__gizmoHandles?.() ?? []).map(h => ({ axis: h.axis, x: h.x, y: h.y })).sort(byAxis);
	const charHandles = (globalThis.__characterGizmoHandles?.() ?? []).map(h => ({ axis: h.axis, x: h.x, y: h.y })).sort(byAxis);
	return {
		cameras: { editor: camera(c.editorCam), active: camera(c.activeCam), shot: camera(c.shotCam), plan: camera(c.planCam) },
		activeIs: c.activeCam && c.activeCam === c.editorCam ? "editor" : c.activeCam && c.activeCam === c.shotCam ? "shot" : c.activeCam && c.activeCam === c.poserCam ? "poser" : c.activeCam ? "other" : "editor",
		lookThroughShot: Boolean(c.lookThroughShot), frame: c.tlFrame, playing: Boolean(c.playing),
		selection: readSelection(), handles, charHandles, pathPointIndex: c.pathPointIndex ?? null, objectPathOwnerId: c.objectPathOwnerId ?? null,
		history: globalThis.__sceneHistory ? globalThis.__sceneHistory() : null,
		pointerLocked: Boolean(document.pointerLockElement), cursor: document.querySelector("canvas[data-engine]")?.style.cursor ?? "",
		doc: await readDoc(),
	};
}

/** What `view.open` takes beside the state when the session makes the cameras (cc-view page/slots/input.rs page_start). */
export const readStart = ({ planZoom = 1 } = {}) => ({ chrome: readChrome(), planZoom, activeCharacter: globalThis.__cozyclay?.activeChar?.id ?? null });
