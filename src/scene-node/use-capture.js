import { useRef, useMemo } from "react";
import { shotAtFrame } from "../cuts.js";
import { sampleAt } from "../sample-at.js";
import { applyCameraOptics } from "../camera-optics.js";
import { placementAt } from "../root-path.js";
import { proxyYaw } from "../proxy-figure.jsx";
import { isProxyFigure } from "../scenes.js";
import { snapshotExportRig, restoreExportRig } from "../shell/export-rig.js";
import { withPoseFadeLifted } from "../pose-fade.js";

// Filmstrips and exports sample the same live scene. Restore synchronously
// before returning a plate so the playhead and unsaved IK previews stay put.
export function useCapture(view) {
	const { propFrameRef, syncCarriers, propSyncRef, source, shotCamRef, shots, playbackScene, poseAt, rigs, characters,
		tlPlaying, shotOutput, activeSceneId, sceneObjects, keyLight, lighting, floor, filmback, fovDeg, tlFrameCount, tlFps } = view;
	const captureRef = useRef(null);
	const revision = useMemo(() => ({ source, activeSceneId, sceneObjects, characters, rigs, keyLight, lighting, floor, filmback, fovDeg, tlFrameCount, tlFps }), [source, activeSceneId, sceneObjects, characters, rigs, keyLight, lighting, floor,
		filmback, fovDeg, tlFrameCount, tlFps]);
	function sync(frame) {
		propFrameRef.current = frame;
		source?.seek(frame);
		syncCarriers();
		propSyncRef.current?.();
	}
	function withExportFrame(frame, render = null, capture = captureRef.current) {
		const cam = shotCamRef.current;
		if (!cam || !capture) throw new Error("The shot renderer is not ready");
		const prev = propFrameRef.current;
		const camera = cam.clone(false);
		const snapshots = Object.values(rigs).map(snapshotExportRig);
		const proxies = [];
		if (characters.some(isProxyFigure)) capture.scene?.traverse(node => {
			const id = node.userData.characterPick;
			if (id && characters.some(entry => entry.id === id && isProxyFigure(entry))) {
				proxies.push({ node, id, position: node.position.clone(), quaternion: node.quaternion.clone() });
			}
		});
		try {
			for (const entry of characters) {
				const proxy = proxies.find(row => row.id === entry.id);
				const node = proxy?.node ?? rigs[entry.id]?.parent;
				if (!node) continue;
				const at = placementAt(entry, frame, { shotAt: f => shotAtFrame(shots, f) });
				node.position.set(at.x, entry.y ?? 0, at.z);
				node.rotation.y = proxy ? proxyYaw(at.rot, at.posture) : at.rot * Math.PI / 180;
				node.updateMatrixWorld(true);
			}
			poseAt(frame, false);
			const row = shotAtFrame(shots, frame);
			const framing = sampleAt(playbackScene, row, frame).camera;
			if (framing) {
				cam.position.copy(framing.pos);
				cam.rotation.set(framing.pitch, framing.yaw, (framing.rollDeg ?? 0) * Math.PI / 180, "YXZ");
				cam.fov = framing.fovDeg;
			}
			applyCameraOptics(cam, row?.optics);
			return withPoseFadeLifted(() => sync(frame), () => {
				const plate = capture.render();
				return render ? render(plate) : plate;
			});
		} finally {
			for (const snapshot of snapshots) restoreExportRig(snapshot);
			for (const { node, position, quaternion } of proxies) {
				node.position.copy(position);
				node.quaternion.copy(quaternion);
				node.updateMatrixWorld(true);
			}
			cam.copy(camera, false);
			sync(prev);
		}
	}
	return { captureRef, withExportFrame, shotPreview: {
		revision, aspect: shotOutput.aspect, paused: tlPlaying,
		open: size => shotCamRef.current && captureRef.current?.createExportCapture(size),
		draw: (frame, target) => withExportFrame(frame, null, target),
	} };
}
