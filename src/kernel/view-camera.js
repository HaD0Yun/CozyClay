/** The scene graph a reader of `editorCam.parent` walks: none is mounted, so it holds nothing. */
const NO_SCENE = Object.freeze({ isScene: true, background: null, fog: null, children: [], updateMatrixWorld() {}, traverse() {} });

const vector = values => ({
	x: values[0], y: values[1], z: values[2], ...(values.length === 4 ? { w: values[3] } : {}),
	toArray: () => values.slice(),
});

// Camera pitch, yaw and roll use YXZ order, including at the poles.
function angles(world) {
	const pole = Math.abs(world[9]) >= 0.9999999;
	return {
		order: "YXZ",
		x: -Math.asin(Math.max(-1, Math.min(1, world[9]))),
		y: pole ? Math.atan2(-world[2], world[0]) : Math.atan2(world[8], world[10]),
		z: pole ? 0 : Math.atan2(world[1], world[5]),
	};
}

/** A camera of the session's state (the oracle's camera shape) as the fields a three.js camera reader takes. */
export function cameraOf(c, place = null) {
	if (!c) return null;
	const v = c.viewOffset, position = vector(c.position), rotation = angles(c.world);
	if (place) position.set = (x, y, z) => place({ position: { x, y, z }, pitch: rotation.x, yaw: rotation.y, roll: rotation.z, fov: c.fov });
	return {
		isCamera: true, type: c.type, parent: NO_SCENE,
		position, rotation, quaternion: vector(c.quaternion), up: vector(c.up),
		matrixWorld: { elements: c.world.map(n => n ?? NaN) }, projectionMatrix: { elements: c.projection.map(n => n ?? NaN) },
		fov: c.fov ?? undefined, aspect: c.aspect ?? undefined, near: c.near, far: c.far, zoom: c.zoom,
		left: c.left ?? undefined, right: c.right ?? undefined, top: c.top ?? undefined, bottom: c.bottom ?? undefined,
		view: v ? { enabled: true, ...v } : null,
	};
}
