// Page-side readers of the screen oracle, evaluated in the Studio page (one string each, through CDP). They read only
// the page's own QA hooks (window.__cozyclay, __cozyclayProject, __gizmoHandles, __objectPick, __sceneHistory) and the
// three.js scene graph the editor camera hangs in; they change nothing.

/** The three.js camera as numbers (position, quaternion, world matrix, lens). */
const CAMERA = `(cam) => cam ? ({
	type: cam.type, position: cam.position.toArray(), quaternion: cam.quaternion.toArray(), up: cam.up.toArray(),
	world: Array.from(cam.matrixWorld.elements), projection: Array.from(cam.projectionMatrix.elements),
	fov: cam.fov ?? null, aspect: cam.aspect ?? null, near: cam.near, far: cam.far, zoom: cam.zoom,
	left: cam.left ?? null, right: cam.right ?? null, top: cam.top ?? null, bottom: cam.bottom ?? null,
	viewOffset: cam.view && cam.view.enabled ? { fullWidth: cam.view.fullWidth, fullHeight: cam.view.fullHeight, offsetX: cam.view.offsetX, offsetY: cam.view.offsetY, width: cam.view.width, height: cam.view.height } : null,
}) : null`;

const RECT = `(el) => { if (!el) return null; const b = el.getBoundingClientRect(); return [b.x, b.y, b.width, b.height]; }`;

/** Viewport setup: window, canvas and pane rectangles, pixel ratio, workspace layout. */
export const SETUP = `(() => {
	const rect = ${RECT}; const c = window.__cozyclay; const canvas = document.querySelector("canvas[data-engine]");
	return { window: [innerWidth, innerHeight], dpr: devicePixelRatio, canvas: rect(canvas), buffer: canvas ? [canvas.width, canvas.height] : null,
		mainPane: rect(c.mainPane), insetPane: rect(c.insetPane), lookThroughShot: Boolean(c.lookThroughShot), frameCount: c.frameCount };
})()`;

/** The active scene of the page's document, as the project file writes it. */
const SCENE = `(async () => {
	const text = await window.__cozyclayProject.export("Oracle");
	const doc = typeof text === "string" ? JSON.parse(text) : text;
	const scenes = doc.scenes ?? doc.scenesDocument;
	const scene = scenes.scenes.find(s => s.id === scenes.activeSceneId) ?? scenes.scenes[0];
	return { activeSceneId: scenes.activeSceneId, scene };
})()`;

/** What a user sees changed by a gesture: cameras, selection, handles, frame, history, document. */
export const STATE = `(async () => {
	const camera = ${CAMERA}; const c = window.__cozyclay;
	const selection = [...document.querySelectorAll('[role=treeitem][aria-selected=true]')].map(e => e.dataset.nodeId).sort();
	const handles = (window.__gizmoHandles?.() ?? []).map(h => ({ axis: h.axis, x: h.x, y: h.y })).sort((a, b) => a.axis < b.axis ? -1 : a.axis > b.axis ? 1 : 0);
	const charHandles = (window.__characterGizmoHandles?.() ?? []).map(h => ({ axis: h.axis, x: h.x, y: h.y })).sort((a, b) => a.axis < b.axis ? -1 : a.axis > b.axis ? 1 : 0);
	return {
		cameras: { editor: camera(c.editorCam), active: camera(c.activeCam), shot: camera(c.shotCam), plan: camera(c.planCam) },
		activeIs: c.activeCam === c.editorCam ? "editor" : c.activeCam === c.shotCam ? "shot" : c.activeCam === c.poserCam ? "poser" : "other",
		lookThroughShot: Boolean(c.lookThroughShot), frame: c.tlFrame, playing: Boolean(c.playing),
		selection, handles, charHandles, pathPointIndex: c.pathPointIndex ?? null, objectPathOwnerId: c.objectPathOwnerId ?? null,
		history: window.__sceneHistory ? window.__sceneHistory() : null,
		pointerLocked: Boolean(document.pointerLockElement), cursor: document.querySelector("canvas[data-engine]")?.style.cursor ?? "",
		doc: await ${SCENE},
	};
})()`;

/** The editor camera alone, for the moves inside a drag. */
export const CAMERA_ONLY = `(() => { const camera = ${CAMERA}; return camera(window.__cozyclay.editorCam); })()`;

/**
 * The scene graph the viewport draws at the current frame: every visible drawable with its owner (the first
 * ancestor's pick mark), layers, world matrix, geometry summary and materials; the lights; the cameras and the
 * export camera at this frame (sampleStateAt). Geometry is summarised (counts, local bounds, a rounded position sum)
 * so the draw list of the port is compared item by item without shipping meshes.
 */
export const DRAW = `(() => {
	const camera = ${CAMERA}; const c = window.__cozyclay; const scene = c.editorCam.parent;
	const OWNER_KEYS = ["sceneObjectId", "characterPick", "shotCameraPick", "keyLightPick", "pathIndex", "pathRing", "craneIndex", "craneRing", "emptyPick", "emptyMarker", "lightMarker", "lightCone", "sceneLight", "gizmoHandleProxy", "cutoutTexture"];
	const ownerOf = (node) => { const marks = {}; for (let n = node; n; n = n.parent) for (const k of OWNER_KEYS) if (n.userData && n.userData[k] !== undefined && n.userData[k] !== null && marks[k] === undefined) marks[k] = n.userData[k]; return marks; };
	const shown = (node) => { for (let n = node; n; n = n.parent) if (!n.visible) return false; return true; };
	const hex = (col) => col && col.isColor ? col.getHexString() : null;
	const mat = (m) => m ? ({ type: m.type, color: hex(m.color), emissive: hex(m.emissive), opacity: m.opacity, transparent: m.transparent, visible: m.visible, side: m.side, depthTest: m.depthTest, depthWrite: m.depthWrite, vertexColors: m.vertexColors, map: Boolean(m.map), wireframe: Boolean(m.wireframe), roughness: m.roughness ?? null, metalness: m.metalness ?? null, linewidth: m.linewidth ?? null }) : null;
	const geo = (g) => {
		if (!g) return null;
		const p = g.attributes?.position; if (!g.boundingBox) g.computeBoundingBox();
		let sx = 0, sy = 0, sz = 0;
		if (p) for (let i = 0; i < p.count; i++) { sx += p.getX(i); sy += p.getY(i); sz += p.getZ(i); }
		const b = g.boundingBox;
		return { type: g.type, vertices: p ? p.count : 0, indices: g.index ? g.index.count : 0, groups: g.groups.length, drawRange: [g.drawRange.start, g.drawRange.count === Infinity ? -1 : g.drawRange.count], box: b && isFinite(b.min.x) ? [b.min.x, b.min.y, b.min.z, b.max.x, b.max.y, b.max.z] : null, sum: [sx, sy, sz], attributes: Object.keys(g.attributes).sort() };
	};
	scene.updateMatrixWorld(true);
	const items = [], lights = [];
	scene.traverse((node) => {
		if (node.isLight) { if (shown(node)) lights.push({ type: node.type, color: hex(node.color), intensity: node.intensity, world: Array.from(node.matrixWorld.elements), target: node.target ? Array.from(node.target.matrixWorld.elements).slice(12, 15) : null, castShadow: node.castShadow, distance: node.distance ?? null, angle: node.angle ?? null, penumbra: node.penumbra ?? null, decay: node.decay ?? null, groundColor: hex(node.groundColor), owner: ownerOf(node) }); return; }
		if (!(node.isMesh || node.isLine || node.isPoints || node.isSprite)) return;
		if (!shown(node)) return;
		const kind = node.isInstancedMesh ? "InstancedMesh" : node.isSkinnedMesh ? "SkinnedMesh" : node.isLineSegments ? "LineSegments" : node.isLine ? "Line" : node.isPoints ? "Points" : node.isSprite ? "Sprite" : "Mesh";
		items.push({ kind, name: node.name, layers: node.layers.mask, owner: ownerOf(node), world: Array.from(node.matrixWorld.elements), geometry: geo(node.geometry), materials: (Array.isArray(node.material) ? node.material : [node.material]).map(mat), castShadow: node.castShadow, receiveShadow: node.receiveShadow, renderOrder: node.renderOrder, instances: node.isInstancedMesh ? node.count : null });
	});
	let sampled = null;
	try { const s = c.sampleStateAt(c.tlFrame); sampled = s ? JSON.parse(JSON.stringify({ camera: s.camera ?? null, filmback: s.filmback ?? null })) : null; } catch (e) { sampled = { error: String(e && e.message || e) }; }
	return { frame: c.tlFrame, background: scene.background && scene.background.isColor ? hex(scene.background) : (scene.background ? scene.background.type ?? "texture" : null), fog: scene.fog ? { type: scene.fog.type, color: hex(scene.fog.color), near: scene.fog.near ?? null, far: scene.fog.far ?? null, density: scene.fog.density ?? null } : null,
		cameras: { editor: camera(c.editorCam), active: camera(c.activeCam), shot: camera(c.shotCam) }, exportCamera: sampled, items, lights };
})()`;

/**
 * Screen points over the viewport where the canvas itself is on top (no panel over it), with what the page's own
 * object picker answers there and the gizmo handles. A grid of `nx` x `ny` points inside the main pane.
 */
export const SURVEY = (nx, ny) => `(() => {
	const c = window.__cozyclay; const canvas = document.querySelector("canvas[data-engine]"); const pane = (c.mainPane ?? canvas).getBoundingClientRect();
	const points = [];
	for (let j = 0; j < ${ny}; j++) for (let i = 0; i < ${nx}; i++) {
		const x = Math.round(pane.x + ((i + 0.5) / ${nx}) * pane.width), y = Math.round(pane.y + ((j + 0.5) / ${ny}) * pane.height);
		if (document.elementFromPoint(x, y) !== canvas) continue;
		points.push({ x, y, id: window.__objectPick ? window.__objectPick(x, y) : null });
	}
	return { points, handles: (window.__gizmoHandles?.() ?? []).filter(h => document.elementFromPoint(Math.round(h.x), Math.round(h.y)) === canvas), charHandles: (window.__characterGizmoHandles?.() ?? []).filter(h => document.elementFromPoint(Math.round(h.x), Math.round(h.y)) === canvas) };
})()`;
