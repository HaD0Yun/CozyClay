import { Euler, Matrix4, PlaneGeometry, Vector3 } from "three";

// Camera coordinates are right, up, back. Solve the two perspective bounds
// at each corner's own depth, including the near face and camera roll.
function fitBox(size, axes, slope, aspect) {
	if (!Array.isArray(size) || size.length !== 3 || !size.some(n => n > 0) ||
		!Array.from(size).every(n => Number.isFinite(n) && n >= 0)) {
		throw new RangeError("orbit size needs a positive vertical span or full [width,height,depth]");
	}
	let distance = 0;
	for (let i = 0; i < 8; i++) {
		const x = size[0] * (i & 1 ? .5 : -.5), y = size[1] * (i & 2 ? .5 : -.5), z = size[2] * (i & 4 ? .5 : -.5);
		const dot = k => x * axes[k] + y * axes[k + 1] + z * axes[k + 2];
		const extent = Math.max(Math.abs(dot(0)) / aspect, Math.abs(dot(4)));
		distance = Math.max(distance, dot(8) + Math.max(.11, extent / (.88 * slope)));
	}
	return distance;
}

export function orbit(center, size, yaw = 0, pitch = 0, fov = 35, roll = 0, aspect = 16 / 9) {
	const target = center?.isVector3 ? center.toArray() : center;
	if (!Array.isArray(target) || target.length !== 3 || ![...target, yaw, pitch, fov, roll, aspect].every(Number.isFinite)
		|| aspect <= 0 || fov <= 0 || fov >= 180 || Math.abs(pitch) > Math.PI / 2) {
		throw new RangeError("orbit([x,y,z],size,yaw,pitch,fov,roll,aspect) needs radians, pitch within ±π/2 and 0 < fov < 180 degrees");
	}
	// Keep lookAt's right vector defined even for overhead shots.
	const limit = Math.PI / 2 - 1e-5;
	const axes = new Matrix4().makeRotationFromEuler(new Euler(-Math.max(-limit, Math.min(pitch, limit)), yaw, roll, "YXZ")).elements;
	const slope = Math.tan(fov * Math.PI / 360);
	const distance = Number.isFinite(size) && size > 0 ? size / (2 * slope) : fitBox(size, axes, slope, aspect);
	return [...target.map((v, k) => v + axes[k + 8] * distance), ...target, fov, roll];
}

// Parametric surfaces keep their index, UVs and buffers across seeks. Blend
// normals across coincident seam vertices without welding their UVs.
export function surface(cols, rows, point) {
	if (![cols, rows].every(n => Number.isInteger(n) && n > 0) || (cols + 1) * (rows + 1) > 1048576) {
		throw new RangeError("surface needs positive integer segments and at most 1048576 vertices");
	}
	const shape = new PlaneGeometry(1, 1, cols, rows);
	const { position, uv, normal } = shape.attributes;
	const a = new Vector3(), b = new Vector3();
	function seam(i, j) {
		if (a.fromBufferAttribute(position, i).distanceToSquared(b.fromBufferAttribute(position, j)) > 1e-14) return;
		a.fromBufferAttribute(normal, i).add(b.fromBufferAttribute(normal, j));
		if (a.lengthSq() < 1e-12) return;
		a.normalize();
		normal.setXYZ(i, a.x, a.y, a.z);
		normal.setXYZ(j, a.x, a.y, a.z);
	}
	shape.update = (sample = point) => {
		for (let i = 0; i < uv.count; i++) {
			const p = sample(uv.getX(i), uv.getY(i));
			if (p?.isVector3) a.copy(p);
			else if (p) a.fromArray(p);
			if (!p || !Number.isFinite(a.x) || !Number.isFinite(a.y) || !Number.isFinite(a.z)) {
				throw new TypeError("surface point(u,v) must return finite [x,y,z] at vertex " + i);
			}
			position.setXYZ(i, a.x, a.y, a.z);
		}
		position.needsUpdate = true;
		shape.computeVertexNormals();
		for (let i = 0; i < position.count; i += cols + 1) seam(i, i + cols);
		for (let i = 0; i <= cols; i++) seam(i, i + rows * (cols + 1));
		if (shape.boundingBox) shape.computeBoundingBox();
		if (shape.boundingSphere) shape.computeBoundingSphere();
		return shape;
	};
	return shape.update();
}
