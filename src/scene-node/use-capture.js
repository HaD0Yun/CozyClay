import { useRef, useMemo } from "react";
import { syncStage, wake } from "./scene-page.js";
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
		tlPlaying, shotOutput, sketch, autoColor, activeSceneId, sceneObjects, keyLight, lighting, floor, filmback, fovDeg, tlFrameCount, tlFps } = view;
	const captureRef = useRef(null);
	const revision = useMemo(() => ({ source, sketch, autoColor, activeSceneId, sceneObjects, characters, rigs, keyLight, lighting, floor, filmback, fovDeg, tlFrameCount, tlFps }), [source, sketch, autoColor, activeSceneId, sceneObjects, characters, rigs, keyLight, lighting, floor,
		filmback, fovDeg, tlFrameCount, tlFps]);
	function sync(frame, capture) {
		propFrameRef.current = frame;
		if (source) wake(source);
		source?.seek(frame);
		// Offscreen samples run between display frames, bypassing useFrame.
		if (source && capture.scene) syncStage(capture.scene, source);
		syncCarriers();
		propSyncRef.current?.();
	}
	function sampleFrames(frames, capture, draw) {
		const cam = shotCamRef.current;
		if (!cam || !capture) throw new Error("The shot renderer is not ready");
		const prev = propFrameRef.current;
		const camera = cam.clone(false);
		const snapshots = Object.values(rigs).map(snapshotExportRig), figuresBack = source?.figures.hold();
		const proxies = [];
		if (characters.some(isProxyFigure)) capture.scene?.traverse(node => {
			const id = node.userData.characterPick;
			if (id && characters.some(entry => entry.id === id && isProxyFigure(entry))) {
				proxies.push({ node, id, position: node.position.clone(), quaternion: node.quaternion.clone() });
			}
		});
		function sample(frame, index) {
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
			sync(frame, capture);
			const row = shotAtFrame(shots, frame);
			const framing = row ? sampleAt(playbackScene, row, frame).camera : null;
			if (framing) {
				cam.position.copy(framing.pos);
				cam.rotation.set(framing.pitch, framing.yaw, (framing.rollDeg ?? 0) * Math.PI / 180, "YXZ");
				cam.fov = framing.fovDeg;
			} else if (source?.camera?.isPerspectiveCamera) {
				cam.position.copy(source.camera.position);
				cam.quaternion.copy(source.camera.quaternion);
				cam.fov = source.camera.fov;
				cam.updateProjectionMatrix();
			}
			applyCameraOptics(cam, row?.optics);
			return draw(frame, index);
		}
		function restore() {
			for (const snapshot of snapshots) restoreExportRig(snapshot);
			for (const { node, position, quaternion } of proxies) {
				node.position.copy(position);
				node.quaternion.copy(quaternion);
				node.updateMatrixWorld(true);
			}
			cam.copy(camera, false);
		}
		// A sheet is one synchronous visit to the timeline. Reset partial poses
		// and optics between shots, but animate the playhead only once on exit.
		try {
			return withPoseFadeLifted(null, () => {
				let result;
				for (let i = 0; i < frames.length; i++) {
					if (i) restore();
					result = sample(frames[i], i);
				}
				return result;
			});
		} finally {
			restore();
			try { sync(prev, capture); figuresBack?.(); }
			catch (error) { source?.runtimeErrors?.record(error, prev); }
		}
	}
	function withExportFrame(frame, renderPass = null, capture = captureRef.current) {
		// Depth passes already draw their own target. Do not render colour too.
		return sampleFrames([frame], capture, () => renderPass ? renderPass() : capture.render());
	}
	return { captureRef, withExportFrame, shotPreview: {
		revision, aspect: shotOutput.aspect, paused: tlPlaying,
		ready: () => Boolean(shotCamRef.current && captureRef.current),
		open: size => shotCamRef.current && captureRef.current?.createExportCapture(size),
		draw: (frame, target) => withExportFrame(frame, null, target),
		sampleFrames,
	} };
}
