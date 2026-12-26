export function createCameraSampleCache(frameCount, camera) {
	let values = null, sampled = null, lastState = null;
	function rememberCameraState() {
		if (!camera?.position || !camera.quaternion) return;
		lastState ??= Array(8);
		lastState[0] = camera.position.x;
		lastState[1] = camera.position.y;
		lastState[2] = camera.position.z;
		lastState[3] = camera.quaternion.x;
		lastState[4] = camera.quaternion.y;
		lastState[5] = camera.quaternion.z;
		lastState[6] = camera.quaternion.w;
		lastState[7] = camera.fov;
	}
	function cameraStateMatches() {
		return lastState && camera?.position && camera.quaternion
			&& [camera.position.x, camera.position.y, camera.position.z, camera.quaternion.x, camera.quaternion.y,
				camera.quaternion.z, camera.quaternion.w, camera.fov].every((value, index) => value === lastState[index]);
	}
	function cachedCameraKey(frame) {
		if (!sampled?.[frame]) return null;
		const offset = frame * 7, rollDeg = values[offset + 6];
		return { frame, ease: "linear", framing: {
			pos: { x: values[offset], y: values[offset + 1], z: values[offset + 2] },
			yaw: values[offset + 3], pitch: values[offset + 4], fovDeg: values[offset + 5],
			...(Number.isFinite(rollDeg) ? { rollDeg } : {}),
		} };
	}
	function rememberCameraKey(key) {
		const { frame, framing } = key;
		if (!values) { values = new Float64Array(frameCount * 7); sampled = new Uint8Array(frameCount); }
		const offset = frame * 7;
		values[offset] = framing.pos.x;
		values[offset + 1] = framing.pos.y;
		values[offset + 2] = framing.pos.z;
		values[offset + 3] = framing.yaw;
		values[offset + 4] = framing.pitch;
		values[offset + 5] = framing.fovDeg;
		values[offset + 6] = framing.rollDeg ?? Number.NaN;
		sampled[frame] = 1;
	}
	return { rememberCameraState, cameraStateMatches, cachedCameraKey, rememberCameraKey, clear: () => { values = sampled = null; } };
}
