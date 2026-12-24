import { useEffectEvent, useLayoutEffect, useRef } from "react";
import { Box3, Quaternion, Vector3 } from "three";
import { chooseIkEntryPose } from "../ik-camera.js";
import { forwardFrom, aimAt } from "../controls.jsx";
import { bodyScale } from "../lowvis/studio/figure.js";
import { placementOf } from "../motion/placement-keys.js";
import { playbackFrame } from "../motion/playback-frame-store.js";
import { distanceToShow, openStageRect } from "./open-stage.js";

const UP = new Vector3(0, 1, 0);

function figureWellInView(camera, at, baseY, size, open) {
	if (!open) return false;
	camera.updateMatrixWorld(true);
	const tanHalf = Math.tan(camera.fov * Math.PI / 360), { width: canvasW, height: canvasH } = open.canvas, aspect = canvasW / canvasH;
	const cx = (open.left + open.right) / 2, cy = (open.top + open.bottom) / 2;
	const project = world => {
		const local = world.clone().applyMatrix4(camera.matrixWorldInverse);
		if (local.z >= -0.3 * size) return null;
		return { x: cx + (local.x / (-local.z * tanHalf * aspect)) * (canvasW / 2), y: cy - (local.y / (-local.z * tanHalf)) * (canvasH / 2) };
	};
	const right = new Vector3(1, 0, 0).applyQuaternion(camera.quaternion).multiplyScalar(0.45 * size);
	const mid = new Vector3(at.x, baseY + 0.95 * size, at.z);
	const pts = [new Vector3(at.x, baseY, at.z), new Vector3(at.x, baseY + 1.85 * size, at.z), mid.clone().add(right), mid.clone().sub(right)].map(project);
	const padX = open.width * 0.08, padRight = Math.max(padX, 52), padY = open.height * 0.06;
	if (pts.some(p => !p || p.x < open.left + padX || p.x > open.right - padRight || p.y < open.top + padY || p.y > open.bottom - padY)) return false;
	const heightPx = pts[0].y - pts[1].y;
	return heightPx >= open.height * 0.22 && heightPx <= open.height * 0.85;
}

function aimPoseCamera(camera, lookRef, target) {
	const { yaw, pitch } = aimAt(camera.position, target);
	Object.assign(lookRef.current, { yaw, pitch });
	camera.rotation.order = "YXZ";
	camera.rotation.set(pitch, yaw, 0);
	camera.updateMatrixWorld(true);
}

/** Where the body stands and how tall it is against a person of 1.8 m: { x, z, rot, baseY, size }. */
function bodySpot(subject) {
	if (!subject.figure) return { ...placementOf(subject, subject.ikEdits?.keys, playbackFrame()), baseY: subject.y ?? 0, size: bodyScale(subject) };
	const { figure, facing } = subject.figure, box = new Box3().setFromObject(figure), middle = box.getCenter(new Vector3());
	const front = facing.clone().applyQuaternion(figure.getWorldQuaternion(new Quaternion()));
	return { x: middle.x, z: middle.z, rot: Math.atan2(front.x, front.z) * 180 / Math.PI, baseY: box.min.y, size: (box.max.y - box.min.y) / 1.8 };
}

/** The posing view: it opens on the body and remembers where it was for each one. Returns the way to frame it again. */
export function usePoseCamera(view, subject, moved) {
	const { ikMode, poserCamRef, poserLook, editorCamRef, shotCamRef, lookThroughShot, setTlPlaying } = view;
	const memory = useRef(new Map());
	const enterPose = useEffectEvent(() => {
		setTlPlaying(false);
		const camera = poserCamRef.current;
		if (!camera) return;
		const rememberedPose = memory.current.get(subject.id);
		const pose = chooseIkEntryPose({ rememberedPose,
			editorPose: editorCamRef.current, shotPose: shotCamRef.current, lookThroughShot });
		if (pose) {
			camera.position.copy(pose.position);
			camera.quaternion.copy(pose.quaternion);
			camera.rotation.order = "YXZ";
			// Frame the whole figure in the open pose viewport whenever it sits off-edge, clipped, too small or behind the camera.
			const at = bodySpot(subject), { size, baseY } = at;
			const center = new Vector3(at.x, baseY + 0.95 * size, at.z);
			const open = openStageRect();
			if (!figureWellInView(camera, at, baseY, size, open)) {
				const reach = distanceToShow(camera, 0.95 * size, 0.55 * size, open);
				const dir = new Vector3(0.26, 0.15, 1).normalize().applyAxisAngle(UP, ((at.rot ?? 0) * Math.PI) / 180);
				camera.position.copy(center).addScaledVector(dir, reach);
				aimPoseCamera(camera, poserLook, center);
			} else Object.assign(poserLook.current, { yaw: camera.rotation.y, pitch: camera.rotation.x });
		}
		const cache = memory.current;
		return () => { cache.set(subject.id, { position: camera.position.clone(), quaternion: camera.quaternion.clone(), ...poserLook.current }); };
	});
	useLayoutEffect(() => ikMode ? enterPose() : undefined, [ikMode, subject.id]);
	return function framePoseCamera(target, reach) {
		const camera = view.poserCamRef.current;
		if (!camera) return;
		const open = openStageRect(), at = bodySpot(subject), { size, baseY } = at;
		const aim = subject.id ? new Vector3(at.x, baseY + 0.95 * size, at.z) : new Vector3(target.x, target.y, target.z);
		const distance = subject.id ? distanceToShow(camera, 0.95 * size, 0.55 * size, open) : distanceToShow(camera, reach * 0.55, reach * 0.55, open);
		const back = forwardFrom(view.poserLook.current.yaw, view.poserLook.current.pitch).multiplyScalar(-distance);
		camera.position.set(aim.x + back.x, Math.max(aim.y + back.y, 0.3), aim.z + back.z);
		aimPoseCamera(camera, view.poserLook, aim);
		moved();
		window.dispatchEvent(new Event("cozyclay:editor-framed"));
	};
}
