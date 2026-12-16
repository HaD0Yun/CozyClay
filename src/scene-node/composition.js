import { CatmullRomCurve3, Euler, Matrix4, PlaneGeometry, Vector3 } from "three";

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

// Parallel transport along the centreline. Reuse the indexed surface for
// every pose, including a changing taper, with one profile sample per ring.
export function tube(points, radius = .03, sides = 8) {
	if (!Array.isArray(points) || points.length < 2 || !Number.isInteger(sides) || sides < 3) {
		throw new RangeError("tube needs at least two points and three sides");
	}
	const steps = Math.max(12, 5 * (points.length - 1));
	if ((steps + 1) * (sides + 1) > 1048576) throw new RangeError("Too many tube vertices");
	const path = new CatmullRomCurve3(), center = new Vector3(), p = new Vector3();
	// Match the float UVs on the indexed grid. Each ring uses the same angles.
	const circle = Array.from({ length: sides + 1 }, (_, i) => {
		const a = 2 * Math.PI * Math.fround(i / sides);
		return [Math.cos(a), Math.sin(a)];
	});
	let lastRadius, positionVersion, normalVersion;
	function ring(nodes, profile) {
		if (!Array.isArray(nodes) || nodes.length < 2) throw new RangeError("tube needs at least two points");
		// Coordinates can be edited in place. Keep a snapshot, not references
		// to the caller's vectors. A radius callback can read animated state.
		let changed = profile !== lastRadius || typeof profile === "function" || nodes.length !== path.points.length;
		lastRadius = undefined;
		path.points.length = nodes.length;
		for (let i = 0; i < nodes.length; i++) {
			const point = path.points[i] ??= new Vector3();
			if (nodes[i]?.isVector3) p.copy(nodes[i]);
			else p.fromArray(nodes[i]);
			if (!p.equals(point)) {
				changed = true;
				point.copy(p);
			}
		}
		if (!changed) return null;
		path.updateArcLengths();
		if (!(path.getLength() > 0)) throw new RangeError("tube needs a nonzero path of finite [x,y,z] coordinates");
		const { normals, binormals } = path.computeFrenetFrames(steps, false);
		let last = -1, r = 0;
		return (u, v) => {
			const i = Math.round(v * steps);
			if (i !== last) {
				path.getPointAt(i / steps, center);
				r = typeof profile === "function" ? profile(i / steps) : profile;
				if (!Number.isFinite(r) || r < 0) throw new RangeError("tube radius must be finite and nonnegative");
				last = i;
			}
			const pair = circle[Math.round(u * sides)];
			return p.copy(center).addScaledVector(normals[i], r * pair[0]).addScaledVector(binormals[i], r * pair[1]);
		};
	}
	const shape = surface(sides, steps, ring(points, radius));
	const update = shape.update;
	const { position, normal } = shape.attributes;
	function remember(profile) {
		lastRadius = profile;
		positionVersion = position.version;
		normalVersion = normal.version;
		return shape;
	}
	shape.update = (next = points, profile = radius) => {
		if (position.version !== positionVersion || normal.version !== normalVersion) lastRadius = undefined;
		const sample = ring(next, profile);
		if (sample) update(sample);
		return remember(profile);
	};
	return remember(radius);
}

// Shape-preserving cubic interpolation. The weighted harmonic mean avoids
// overshooting a contact on uneven intervals. Holds and reversals stop.
export function track(f, keys) {
	const invalid = () => { throw new TypeError("track(f, [[frame,value],...]) needs increasing times and matching finite scalars or vectors"); };
	if (!Number.isFinite(f) || !Array.isArray(keys) || !keys.length) invalid();
	const n = keys.length, vector = Array.isArray(keys[0]?.[1]);
	const size = vector ? keys[0][1].length : 1;
	let index = 0, previous = -Infinity;
	for (const key of keys) {
		if (!Array.isArray(key) || key.length !== 2 || !Number.isFinite(key[0]) || key[0] <= previous) invalid();
		const v = key[1];
		if (vector ? !size || !Array.isArray(v) || v.length !== size || !Array.from(v).every(Number.isFinite) : !Number.isFinite(v)) invalid();
		if (key[0] <= f) index++;
		previous = key[0];
	}
	if (index === 0 || index === n) {
		const v = keys[index === 0 ? 0 : n - 1][1];
		return vector ? v.slice() : v;
	}
	const i = index - 1, interval = j => keys[j + 1][0] - keys[j][0];
	const dt = interval(i), u = (f - keys[i][0]) / dt, smooth = u * u * (3 - 2 * u);
	function channel(k) {
		const at = j => vector ? keys[j][1][k] : keys[j][1];
		function velocity(j) {
			if (j === 0 || j === n - 1) return 0;
			const a = interval(j - 1), b = interval(j);
			const left = (at(j) - at(j - 1)) / a, right = (at(j + 1) - at(j)) / b;
			if (left * right <= 0) return 0;
			return 3 * (a + b) / ((a + 2 * b) / left + (2 * a + b) / right);
		}
		return at(i) * (1 - smooth) + at(i + 1) * smooth +
			dt * u * (1 - u) * ((1 - u) * velocity(i) - u * velocity(i + 1));
	}
	return vector ? Array.from({ length: size }, (_, k) => channel(k)) : channel(0);
}

const from = new Vector3(), axis = new Vector3(), up = new Vector3(0, 1, 0);

// A part's two contacts are often already known. Fit its local Y extent
// to them in parent space without changing its cross-section or vertices.
export function span(object, a, b) {
	const geometry = object?.geometry;
	if (!object?.isMesh || !geometry?.isBufferGeometry) throw new TypeError("span needs a mesh");
	if (!geometry.boundingBox) geometry.computeBoundingBox();
	const { min, max } = geometry.boundingBox;
	const height = max.y - min.y;
	if (!(height > 0 && Number.isFinite(height))) throw new RangeError("span needs geometry with positive Y extent");
	if (a?.isVector3) from.copy(a);
	else from.fromArray(a);
	if (b?.isVector3) axis.copy(b);
	else axis.fromArray(b);
	const length = axis.sub(from).length();
	if (!Number.isFinite(length)) throw new RangeError("span needs finite points in parent space");
	object.position.copy(from).addScaledVector(axis, -min.y / height);
	object.scale.y = length / height;
	if (length) object.quaternion.setFromUnitVectors(up, axis.divideScalar(length));
	else object.quaternion.identity();
	return object;
}
