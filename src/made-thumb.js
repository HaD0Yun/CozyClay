// A made card's picture: one 256 px frame of its records drawn by the scene's own object components (props.jsx
// SetProps), so every kind the scene can show, a sculpt, a primitive, a cutout, an imported mesh, a light, is drawn
// the way the viewport draws it and no kind needs a renderer of its own. The camera is the sculpt card's (front
// three-quarter, sculpt-thumb.js), fitted to what is drawn on the scene layer (an Empty's marker is editor furniture
// on the gizmo layer and is left out, as in a shot).
//
// Each render gets its own small offscreen root and loses its WebGL context right after, so a save never holds a
// second context next to the viewport's; renders are serialized. Pictures and meshes arrive from the asset store
// after the first commit, so the frame is taken after a short settle.
import { createElement, Suspense } from "react";
import { createRoot } from "@react-three/fiber";
import * as THREE from "three";
import { SetProps } from "./props.jsx";
import { sculptThumbCamera } from "./sculpt-thumb.js";
import { normalizeSceneObject } from "./scene-objects.js";

const SIZE = 256;
// Target value: long enough for a stored picture or mesh to decode on an ordinary machine (UNVERIFIED by measure).
const SETTLE_MS = 700;
const wait = ms => new Promise(resolve => setTimeout(resolve, ms));

function Lights() {
	return createElement("group", null,
		createElement("hemisphereLight", { args: [0xfff6ea, 0x5a5048, 1.6] }),
		createElement("directionalLight", { args: [0xffffff, 2.2], position: [2, 4, 3] }));
}

/** The box of every visible mesh the camera's layers see, or null when nothing is drawn. */
function drawnBox(root, camera) {
	const box = new THREE.Box3();
	root.updateWorldMatrix(true, true);
	root.traverseVisible(node => { if ((node.isMesh || node.isPoints) && node.layers.test(camera.layers)) box.expandByObject(node, true); });
	return box.isEmpty() ? null : { min: box.min.toArray(), max: box.max.toArray() };
}

async function renderNow(records) {
	const objects = records.map(normalizeSceneObject).filter(Boolean);
	if (!objects.length) return null;
	const canvas = document.createElement("canvas");
	canvas.width = SIZE;
	canvas.height = SIZE;
	const root = createRoot(canvas);
	let gl = null;
	try {
		await root.configure({ gl: { antialias: true, alpha: true, preserveDrawingBuffer: true }, size: { width: SIZE, height: SIZE, top: 0, left: 0 }, dpr: 1, frameloop: "never", flat: true });
		const store = root.render(createElement(Suspense, { fallback: null }, createElement(Lights), createElement(SetProps, { objects })));
		await wait(SETTLE_MS);
		const state = store.getState();
		gl = state.gl;
		// one frame through the loop: every prop's placement and look for frame 0 (props.jsx place)
		state.advance(performance.now());
		const camera = new THREE.PerspectiveCamera(30, 1, 0.01, 100);
		const fit = sculptThumbCamera(drawnBox(state.scene, camera));
		Object.assign(camera, { fov: fit.fov, near: fit.near, far: fit.far });
		camera.position.fromArray(fit.position);
		camera.lookAt(...fit.target);
		camera.updateProjectionMatrix();
		gl.setClearColor(0x000000, 0);
		gl.render(state.scene, camera);
		return canvas.toDataURL("image/png");
	} finally {
		root.unmount();
		gl?.dispose?.();
		gl?.forceContextLoss?.();
	}
}

let queue = Promise.resolve();

/** A PNG data URL of the card's records (made-card-file.js), or null when this browser cannot draw them. */
export function renderMadeThumb(records) {
	const run = queue.then(() => renderNow(Array.isArray(records) ? records : []));
	queue = run.catch(() => {});
	return run.catch(error => {
		console.warn("[cozyclay] could not draw the made card thumbnail", error);
		return null;
	});
}
