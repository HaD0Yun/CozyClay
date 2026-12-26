import { useEffect, useRef } from "react";
import { useFrame } from "@react-three/fiber";
import { shotAtFrame } from "../cuts.js";

// Where no shot covers the playhead, the shot camera is the module's own camera, also while frame(f) moves it. The
// preview, the passes and a new shot then start from the view that captures and measurements use (use-capture.js).
export function SourceCamera({ source, shots, frameRef, camRef, look, setFovDeg, isInterrupted }) {
	const camera = source?.camera?.isPerspectiveCamera ? source.camera : null;
	const uncut = shots.length === 0;
	const lastFov = useRef(null);
	useEffect(() => {
		lastFov.current = camera?.fov ?? null;
		if (camera && uncut) setFovDeg(camera.fov, "source-init");
	}, [camera, uncut, setFovDeg]);
	useFrame(() => {
		const cam = camRef.current;
		if (!cam || !camera || isInterrupted() || shotAtFrame(shots, frameRef.current)) return;
		cam.position.copy(camera.position);
		cam.rotation.setFromQuaternion(camera.quaternion, "YXZ");
		Object.assign(look.current, { yaw: cam.rotation.y, pitch: cam.rotation.x, roll: cam.rotation.z });
		if (cam.fov === camera.fov) { lastFov.current = camera.fov; return; }
		const reset = lastFov.current !== null && Math.abs(lastFov.current - camera.fov) < 1e-6;
		lastFov.current = camera.fov;
		cam.fov = camera.fov;
		setFovDeg(camera.fov, reset ? "source-reset" : "source-init");
		cam.updateProjectionMatrix();
	});
	return null;
}
