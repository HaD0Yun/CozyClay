import { boundOfScene } from "./camera-framing.js";
import { distanceToShow, openStageRect } from "./open-stage.js";
import { forwardFrom, aimAt } from "../controls.jsx";
import { bodyScale } from "../lowvis/studio/figure.js";
import { objectSize } from "../object-size.js";
import { isEffectivelyHidden } from "../scene-objects.js";

/** Bring something into the open part of the view: one place, the whole scene, or the scene from one side. */
export function createViewFraming({ editor, source, ikMode, lookThroughShot, characters, sceneObjects, shotCamRef, editorCamRef, look, editorLook, setCamGlide }) {
	function frameWorldTarget(target, reach) {
		if (ikMode) {
			editor.view.framePoseCamera?.(target, reach);
			return;
		}
		const camera = (lookThroughShot ? shotCamRef : editorCamRef).current;
		const paneLook = lookThroughShot ? look : editorLook;
		if (!camera) return;
		// The picture is drawn around the middle of the open part (viewport-visible-rect.js): only the distance has to fit it.
		const distance = distanceToShow(camera, reach, reach, openStageRect());
		const back = forwardFrom(paneLook.current.yaw, paneLook.current.pitch).multiplyScalar(-distance);
		const position = {
			x: target.x + back.x,
			y: Math.max(target.y + back.y, 0.3),
			z: target.z + back.z,
		};
		if (!lookThroughShot) {
			setCamGlide({ position, target });
			return;
		}
		camera.position.set(position.x, position.y, position.z);
		const angles = aimAt(camera.position, target);
		paneLook.current.yaw = angles.yaw;
		paneLook.current.pitch = angles.pitch;
		camera.rotation.order = "YXZ";
		camera.rotation.set(angles.pitch, angles.yaw, 0);
		editor.view.commitManualCameraFraming();
	}

	function objectBound(entry) {
		const bound = entry && source?.instances.bounds(entry.id);
		if (bound) return bound;
		if (!entry) return null;
		const { width, height, depth } = objectSize(entry);
		return { center: { x: entry.x, y: (entry.y ?? 0) + height / 2, z: entry.z }, reach: Math.max(width, height, depth) / 2 };
	}
	function sceneBounds() {
		const rows = [
			...characters.map(entry => ({ x: entry.x, y: (entry.y ?? 0) + 0.9 * bodyScale(entry), z: entry.z, radius: bodyScale(entry) })),
			...sceneObjects.filter(entry => !isEffectivelyHidden(entry, sceneObjects, characters)).map(entry => {
				const { center, reach } = objectBound(entry);
				return { x: center.x, y: center.y, z: center.z, radius: reach };
			}),
		];
		const eye = editorCamRef.current;
		return boundOfScene(rows, radius => !eye || distanceToShow(eye, radius, radius, openStageRect()) + radius <= eye.far);
	}
	function wholeSceneFrame() { return sceneBounds() ?? { target: { x: 0, y: 1, z: 0 }, radius: 2 }; }
	function frameAll() { const { target, radius } = wholeSceneFrame(); frameWorldTarget(target, radius); }
	function setAxisView(axis) {
		const { target, radius } = wholeSceneFrame(), camera = editorCamRef.current;
		if (!camera) return;
		const distance = distanceToShow(camera, radius, radius, openStageRect());
		const offsets = { front: { x: 0, y: radius * 0.2, z: distance }, side: { x: distance, y: radius * 0.2, z: 0 }, top: { x: 0, y: distance, z: 0.001 } };
		const offset = offsets[axis];
		if (!offset || lookThroughShot || ikMode) return;
		setCamGlide({ position: { x: target.x + offset.x, y: Math.max(0.3, target.y + offset.y), z: target.z + offset.z }, target });
	}
	return { frameWorldTarget, objectBound, sceneBounds, frameAll, setAxisView };
}
