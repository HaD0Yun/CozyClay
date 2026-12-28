import * as THREE from "three";
import { fitAspect } from "../shot-frame.js";

const SURFACE_LIFT = 0.014;
const GROUND = new THREE.Plane(new THREE.Vector3(0, 1, 0), 0);
const level = GROUND.clone();
const raycaster = new THREE.Raycaster();
const ndc = new THREE.Vector2(), hit = new THREE.Vector3(), normal = new THREE.Vector3(), dir = new THREE.Vector3();
const normalMatrix = new THREE.Matrix3(), facingPlane = new THREE.Plane();

const isEditorMark = (node) => {
	for (let cur = node; cur; cur = cur.parent) if (cur.userData?.pencilIgnore) return true;
	return false;
};

/** The pointer in the picture the user sees through `camera`: the whole canvas, or the letterboxed shot frame of `pane` (dualview.jsx). */
export function pointerNdc(event, camera, canvas, pane, shotAspect) {
	const bounds = (shotAspect && pane ? pane : canvas).getBoundingClientRect();
	const full = { x: bounds.left, y: bounds.top, w: bounds.width, h: bounds.height };
	const rect = shotAspect ? fitAspect(full, shotAspect) : full;
	if (rect.w <= 0 || rect.h <= 0) return null;
	// between frames the shot camera may hold the canvas's own aspect, not the one it is drawn with
	if (shotAspect && camera.aspect !== shotAspect) {
		camera.aspect = shotAspect;
		camera.updateProjectionMatrix();
	}
	return { x: ((event.clientX - rect.x) / rect.w) * 2 - 1, y: 1 - ((event.clientY - rect.y) / rect.h) * 2 };
}

/** Where that spot of the picture lands on the floor, or on the level `height` above it; null above the horizon. */
export function floorPointIn(camera, at, height = 0) {
	raycaster.setFromCamera(ndc.set(at.x, at.y), camera);
	level.constant = -height;
	return raycaster.ray.intersectPlane(level, hit) && hit.lengthSq() < 250000 ? { x: hit.x, z: hit.z } : null;
}

/** The surface under that spot: a mesh, else the floor, else a plane 5 m in front of the lens. */
export function surfacePointIn(scene, camera, at) {
	raycaster.layers.set(0);
	raycaster.setFromCamera(ndc.set(at.x, at.y), camera);
	const mesh = raycaster.intersectObjects(scene.children, true)
		.find((h) => h.object.isMesh && h.object.visible && !isEditorMark(h.object) && h.object.name !== "grid-floor");
	if (mesh) {
		const p = mesh.point.clone();
		if (mesh.face) {
			normalMatrix.getNormalMatrix(mesh.object.matrixWorld);
			p.addScaledVector(normal.copy(mesh.face.normal).applyMatrix3(normalMatrix).normalize(), SURFACE_LIFT);
		} else p.y += SURFACE_LIFT;
		return [p.x, p.y, p.z];
	}
	if (raycaster.ray.intersectPlane(GROUND, hit) && hit.lengthSq() < 250000) return [hit.x, hit.y + SURFACE_LIFT, hit.z];
	camera.getWorldDirection(dir);
	facingPlane.setFromNormalAndCoplanarPoint(dir.clone().negate(), camera.position.clone().addScaledVector(dir, 5));
	return raycaster.ray.intersectPlane(facingPlane, hit) ? [hit.x, hit.y, hit.z] : null;
}
