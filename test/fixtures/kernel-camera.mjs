// For the browser QA scripts: the page's cameras and rigs as the kernel view holds them, read in the page. The cameras
// of window.__cozyclay (editorCam, shotCam, planCam, activeCam) are the viewport session's (src/kernel/view-shadow.js
// cameraOf: position and quaternion as toArray(), matrixWorld and projectionMatrix as 16 elements), not three.js
// objects, so a point is projected with the session's own matrices, as the pane draws them.
//   sessionFrameExpression()            -> the page expression of the frame the session draws (null: not open)
//   projectExpression(name, points)     -> the page expression of each world point { x, y, z } in the camera's
//                                          normalized device coordinates { x, y, z } (name: editorCam, shotCam, ...)
//   cameraExpression(name)              -> the page expression of { position, quaternion, direction, fov } of a camera
//                                          (direction: the camera's world -Z, as Object3D.getWorldDirection)
//   attachExpression(characterId, bone) -> the page expression of the rig's attach frame (cc-measure `measure.attach`:
//                                          a bone's place and turn at unit scale; no bone: the hips' place at the
//                                          character group's turn) as 16 numbers, or null

const KERNEL = "window.__cozyclayKernelView";

export function sessionFrameExpression() {
	return `(${KERNEL}?.info?.().opened ? ${KERNEL}.info().frame : null)`;
}

export function projectExpression(name, points) {
	return `(async () => {
		const cam = window.__cozyclay?.[${JSON.stringify(name)}];
		if (!cam) return null;
		const { Matrix4, Vector3 } = await import("/test/fixtures/three-math.mjs");
		const world = new Matrix4(), projection = new Matrix4();
		world.elements = Array.from(cam.matrixWorld.elements);
		projection.elements = Array.from(cam.projectionMatrix.elements);
		const view = world.clone().invert();
		return ${JSON.stringify(points)}.map((p) => { const v = new Vector3(p.x, p.y, p.z).applyMatrix4(view).applyMatrix4(projection); return { x: v.x, y: v.y, z: v.z }; });
	})()`;
}

export function cameraExpression(name) {
	return `(() => {
		const cam = window.__cozyclay?.[${JSON.stringify(name)}];
		if (!cam) return null;
		const e = cam.matrixWorld.elements, n = Math.hypot(e[8], e[9], e[10]) || 1;
		return { position: cam.position.toArray(), quaternion: cam.quaternion.toArray(), direction: [-e[8] / n, -e[9] / n, -e[10] / n], fov: cam.fov ?? null };
	})()`;
}

export function attachExpression(characterId, bone = null) {
	return `(() => {
		const k = ${KERNEL};
		if (!k?.kernel || !k.info?.().opened) return null;
		const m = k.kernel.view("measure.attach", { view: k.name, characterId: ${JSON.stringify(characterId)}, bone: ${JSON.stringify(bone)} });
		return m ? Array.from(m) : null;
	})()`;
}

// floorExpression(name, ndc) -> the page expression of the floor point (y = 0) under each normalized device point
// [x, y] of the camera, through the session's own matrices (as Vector3.unproject and a ray to y = 0)
export function floorExpression(name, ndc) {
	return `(async () => {
		const cam = window.__cozyclay?.[${JSON.stringify(name)}];
		if (!cam) return null;
		const { Matrix4, Vector3 } = await import("/test/fixtures/three-math.mjs");
		const world = new Matrix4(), projection = new Matrix4();
		world.elements = Array.from(cam.matrixWorld.elements);
		projection.elements = Array.from(cam.projectionMatrix.elements);
		const back = projection.clone().invert();
		const o = new Vector3().setFromMatrixPosition(world);
		return ${JSON.stringify(ndc)}.map(([nx, ny]) => { const v = new Vector3(nx, ny, 0.5).applyMatrix4(back).applyMatrix4(world).sub(o).normalize(); const t = -o.y / v.y; return { x: o.x + v.x * t, y: 0, z: o.z + v.z * t }; });
	})()`;
}
