// The vector, rotation and camera arithmetic the tests check the Studio's answers against, written out as plain
// functions on plain values: a point { x, y, z }, a quaternion { x, y, z, w } and a matrix as its 16 elements in
// column-major order (the order the kernel hands matrices out in). Each formula is the one the page's former 3D
// library used (the order of the products kept), so a test that checked against that library checks against the same
// numbers.
// No Studio module is imported: the tests' expected values stay independent of the code under test.

export const DEG = Math.PI / 180;
const clamp = (value, min, max) => Math.max(min, Math.min(max, value));

/* ------------------------------------------------------------------ points ---- */

export const vec = (x = 0, y = 0, z = 0) => ({ x, y, z });
export const add = (a, b) => vec(a.x + b.x, a.y + b.y, a.z + b.z);
export const sub = (a, b) => vec(a.x - b.x, a.y - b.y, a.z - b.z);
export const scale = (a, s) => vec(a.x * s, a.y * s, a.z * s);
export const dot = (a, b) => a.x * b.x + a.y * b.y + a.z * b.z;
export const cross = (a, b) => vec(a.y * b.z - a.z * b.y, a.z * b.x - a.x * b.z, a.x * b.y - a.y * b.x);
export const length = a => Math.sqrt(a.x * a.x + a.y * a.y + a.z * a.z);
export const normalize = a => scale(a, 1 / (length(a) || 1));
export const distance = (a, b) => length(sub(a, b));
export const toArray = a => [a.x, a.y, a.z];

/* ------------------------------------------------------------- quaternions ---- */

/** Quaternion.setFromEuler for the orders the Studio uses (angles in radians). */
export function quatFromEuler(x, y, z, order = "XYZ") {
	const c1 = Math.cos(x / 2), c2 = Math.cos(y / 2), c3 = Math.cos(z / 2);
	const s1 = Math.sin(x / 2), s2 = Math.sin(y / 2), s3 = Math.sin(z / 2);
	switch (order) {
		case "XYZ": return { x: s1 * c2 * c3 + c1 * s2 * s3, y: c1 * s2 * c3 - s1 * c2 * s3, z: c1 * c2 * s3 + s1 * s2 * c3, w: c1 * c2 * c3 - s1 * s2 * s3 };
		case "YXZ": return { x: s1 * c2 * c3 + c1 * s2 * s3, y: c1 * s2 * c3 - s1 * c2 * s3, z: c1 * c2 * s3 - s1 * s2 * c3, w: c1 * c2 * c3 + s1 * s2 * s3 };
		case "ZXY": return { x: s1 * c2 * c3 - c1 * s2 * s3, y: c1 * s2 * c3 + s1 * c2 * s3, z: c1 * c2 * s3 + s1 * s2 * c3, w: c1 * c2 * c3 - s1 * s2 * s3 };
		default: throw new Error(`quatFromEuler: order ${order} is not written out`);
	}
}
/** An XYZ Euler in degrees, as a record's rotX, rot, rotZ. */
export const quatFromDegrees = (x, y, z, order = "XYZ") => quatFromEuler(x * DEG, y * DEG, z * DEG, order);
export function quatFromAxisAngle(axis, angle) {
	const s = Math.sin(angle / 2);
	return { x: axis.x * s, y: axis.y * s, z: axis.z * s, w: Math.cos(angle / 2) };
}
/** Quaternion.multiplyQuaternions(a, b): a then b applied on the right (a · b). */
export function quatMultiply(a, b) {
	return {
		x: a.x * b.w + a.w * b.x + a.y * b.z - a.z * b.y,
		y: a.y * b.w + a.w * b.y + a.z * b.x - a.x * b.z,
		z: a.z * b.w + a.w * b.z + a.x * b.y - a.y * b.x,
		w: a.w * b.w - a.x * b.x - a.y * b.y - a.z * b.z,
	};
}
export const quatDot = (a, b) => a.x * b.x + a.y * b.y + a.z * b.z + a.w * b.w;
/** Quaternion.angleTo. */
export const quatAngle = (a, b) => 2 * Math.acos(Math.abs(clamp(quatDot(a, b), -1, 1)));
/** Vector3.applyQuaternion. */
export function rotate(v, q) {
	const tx = 2 * (q.y * v.z - q.z * v.y), ty = 2 * (q.z * v.x - q.x * v.z), tz = 2 * (q.x * v.y - q.y * v.x);
	return vec(v.x + q.w * tx + q.y * tz - q.z * ty, v.y + q.w * ty + q.z * tx - q.x * tz, v.z + q.w * tz + q.x * ty - q.y * tx);
}
/** Quaternion.setFromRotationMatrix (the upper 3x3 of `m`, unscaled). */
export function quatFromMatrix(m) {
	const m11 = m[0], m12 = m[4], m13 = m[8], m21 = m[1], m22 = m[5], m23 = m[9], m31 = m[2], m32 = m[6], m33 = m[10], trace = m11 + m22 + m33;
	if (trace > 0) {
		const s = 0.5 / Math.sqrt(trace + 1.0);
		return { w: 0.25 / s, x: (m32 - m23) * s, y: (m13 - m31) * s, z: (m21 - m12) * s };
	}
	if (m11 > m22 && m11 > m33) {
		const s = 2.0 * Math.sqrt(1.0 + m11 - m22 - m33);
		return { w: (m32 - m23) / s, x: 0.25 * s, y: (m12 + m21) / s, z: (m13 + m31) / s };
	}
	if (m22 > m33) {
		const s = 2.0 * Math.sqrt(1.0 + m22 - m11 - m33);
		return { w: (m13 - m31) / s, x: (m12 + m21) / s, y: 0.25 * s, z: (m23 + m32) / s };
	}
	const s = 2.0 * Math.sqrt(1.0 + m33 - m11 - m22);
	return { w: (m21 - m12) / s, x: (m13 + m31) / s, y: (m23 + m32) / s, z: 0.25 * s };
}
/** Euler.setFromQuaternion(q, "XYZ"), in radians. */
export function eulerXYZFromQuat(q) {
	const m = compose(vec(), q, vec(1, 1, 1));
	const m11 = m[0], m12 = m[4], m13 = m[8], m22 = m[5], m23 = m[9], m32 = m[6], m33 = m[10];
	const y = Math.asin(clamp(m13, -1, 1));
	return Math.abs(m13) < 0.9999999 ? { x: Math.atan2(-m23, m33), y, z: Math.atan2(-m12, m11) } : { x: Math.atan2(m32, m22), y, z: 0 };
}

/* ---------------------------------------------------------------- matrices ---- */

export const identity = () => [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1];
/** Matrix4.compose(position, quaternion, scale). */
export function compose(p, q, s = vec(1, 1, 1)) {
	const x2 = q.x + q.x, y2 = q.y + q.y, z2 = q.z + q.z;
	const xx = q.x * x2, xy = q.x * y2, xz = q.x * z2, yy = q.y * y2, yz = q.y * z2, zz = q.z * z2;
	const wx = q.w * x2, wy = q.w * y2, wz = q.w * z2;
	return [
		(1 - (yy + zz)) * s.x, (xy + wz) * s.x, (xz - wy) * s.x, 0,
		(xy - wz) * s.y, (1 - (xx + zz)) * s.y, (yz + wx) * s.y, 0,
		(xz + wy) * s.z, (yz - wx) * s.z, (1 - (xx + yy)) * s.z, 0,
		p.x, p.y, p.z, 1,
	];
}
/** A record's rigid frame: its place and XYZ degrees, scale 1 unless `withScale`. */
export const recordMatrix = (o, withScale = false) => compose(vec(o.x, o.y, o.z), quatFromDegrees(o.rotX ?? 0, o.rot ?? 0, o.rotZ ?? 0),
	withScale ? vec(o.scaleX ?? 1, o.scaleY ?? 1, o.scaleZ ?? 1) : vec(1, 1, 1));
/** Matrix4.multiplyMatrices(a, b). */
export function multiply(a, b) {
	const out = new Array(16);
	for (let row = 0; row < 4; row += 1) {
		for (let col = 0; col < 4; col += 1) {
			out[col * 4 + row] = a[row] * b[col * 4] + a[4 + row] * b[col * 4 + 1] + a[8 + row] * b[col * 4 + 2] + a[12 + row] * b[col * 4 + 3];
		}
	}
	return out;
}
/** Matrix4.invert (the general inverse; all zeros when singular). */
export function invert(te) {
	const n11 = te[0], n21 = te[1], n31 = te[2], n41 = te[3], n12 = te[4], n22 = te[5], n32 = te[6], n42 = te[7];
	const n13 = te[8], n23 = te[9], n33 = te[10], n43 = te[11], n14 = te[12], n24 = te[13], n34 = te[14], n44 = te[15];
	const t1 = n11 * n22 - n21 * n12, t2 = n11 * n32 - n31 * n12, t3 = n11 * n42 - n41 * n12, t4 = n21 * n32 - n31 * n22;
	const t5 = n21 * n42 - n41 * n22, t6 = n31 * n42 - n41 * n32, t7 = n13 * n24 - n23 * n14, t8 = n13 * n34 - n33 * n14;
	const t9 = n13 * n44 - n43 * n14, t10 = n23 * n34 - n33 * n24, t11 = n23 * n44 - n43 * n24, t12 = n33 * n44 - n43 * n34;
	const det = t1 * t12 - t2 * t11 + t3 * t10 + t4 * t9 - t5 * t8 + t6 * t7;
	if (det === 0) return new Array(16).fill(0);
	const d = 1 / det;
	return [
		(n22 * t12 - n32 * t11 + n42 * t10) * d, (n31 * t11 - n21 * t12 - n41 * t10) * d, (n24 * t6 - n34 * t5 + n44 * t4) * d, (n33 * t5 - n23 * t6 - n43 * t4) * d,
		(n32 * t9 - n12 * t12 - n42 * t8) * d, (n11 * t12 - n31 * t9 + n41 * t8) * d, (n34 * t3 - n14 * t6 - n44 * t2) * d, (n13 * t6 - n33 * t3 + n43 * t2) * d,
		(n12 * t11 - n22 * t9 + n42 * t7) * d, (n21 * t9 - n11 * t11 - n41 * t7) * d, (n14 * t5 - n24 * t3 + n44 * t1) * d, (n23 * t3 - n13 * t5 - n43 * t1) * d,
		(n22 * t8 - n12 * t10 - n32 * t7) * d, (n11 * t10 - n21 * t8 + n31 * t7) * d, (n24 * t2 - n14 * t4 - n34 * t1) * d, (n13 * t4 - n23 * t2 + n33 * t1) * d,
	];
}
/** Vector3.applyMatrix4 (with the perspective divide). */
export function apply(e, v) {
	const w = 1 / (e[3] * v.x + e[7] * v.y + e[11] * v.z + e[15]);
	return vec((e[0] * v.x + e[4] * v.y + e[8] * v.z + e[12]) * w, (e[1] * v.x + e[5] * v.y + e[9] * v.z + e[13]) * w, (e[2] * v.x + e[6] * v.y + e[10] * v.z + e[14]) * w);
}
/** Vector3.transformDirection: the upper 3x3, then normalized. */
export const transformDirection = (e, v) => normalize(vec(e[0] * v.x + e[4] * v.y + e[8] * v.z, e[1] * v.x + e[5] * v.y + e[9] * v.z, e[2] * v.x + e[6] * v.y + e[10] * v.z));
export const position = e => vec(e[12], e[13], e[14]);
const columnLength = (e, c) => Math.hypot(e[c * 4], e[c * 4 + 1], e[c * 4 + 2]);
/** Matrix4.decompose: { position, quaternion, scale }. */
export function decompose(e) {
	const det = e[0] * (e[5] * e[10] - e[9] * e[6]) - e[4] * (e[1] * e[10] - e[9] * e[2]) + e[8] * (e[1] * e[6] - e[5] * e[2]);
	if (det === 0) return { position: position(e), quaternion: { x: 0, y: 0, z: 0, w: 1 }, scale: vec(1, 1, 1) };
	let sx = columnLength(e, 0);
	const sy = columnLength(e, 1), sz = columnLength(e, 2);
	if (det < 0) sx = -sx;
	const m = e.slice();
	for (const [c, s] of [[0, sx], [1, sy], [2, sz]]) for (let r = 0; r < 3; r += 1) m[c * 4 + r] /= s;
	return { position: position(e), quaternion: quatFromMatrix(m), scale: vec(sx, sy, sz) };
}
/** Matrix4.extractRotation: the columns made unit length, no translation. */
export function extractRotation(e) {
	const out = identity();
	for (let c = 0; c < 3; c += 1) {
		const s = 1 / columnLength(e, c);
		for (let r = 0; r < 3; r += 1) out[c * 4 + r] = e[c * 4 + r] * s;
	}
	return out;
}
/** Matrix4.getMaxScaleOnAxis. */
export const maxScaleOnAxis = e => Math.max(columnLength(e, 0), columnLength(e, 1), columnLength(e, 2));
/** Matrix4.makeRotationX / Y / Z (radians), column-major. */
export const rotationX = a => { const c = Math.cos(a), s = Math.sin(a); return [1, 0, 0, 0, 0, c, s, 0, 0, -s, c, 0, 0, 0, 0, 1]; };
export const rotationY = a => { const c = Math.cos(a), s = Math.sin(a); return [c, 0, -s, 0, 0, 1, 0, 0, s, 0, c, 0, 0, 0, 0, 1]; };
export const rotationZ = a => { const c = Math.cos(a), s = Math.sin(a); return [c, s, 0, 0, -s, c, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1]; };

/* ------------------------------------------------------------------ camera ---- */

/** Matrix4.lookAt(eye, target, up): the rotation that turns -z toward the target. */
function lookAtRotation(eye, target, up = vec(0, 1, 0)) {
	let z = sub(eye, target);
	if (dot(z, z) === 0) z = vec(z.x, z.y, 1);
	z = normalize(z);
	let x = cross(up, z);
	if (dot(x, x) === 0) {
		z = normalize(Math.abs(up.z) === 1 ? vec(z.x + 0.0001, z.y, z.z) : vec(z.x, z.y, z.z + 0.0001));
		x = cross(up, z);
	}
	x = normalize(x);
	const y = cross(z, x);
	return [x.x, x.y, x.z, 0, y.x, y.y, y.z, 0, z.x, z.y, z.z, 0, 0, 0, 0, 1];
}
/**
 * A perspective camera standing at `eye` and looking at `target` (PerspectiveCamera.lookAt, then updateMatrixWorld):
 * { position, matrixWorld, matrixWorldInverse, projectionMatrix }. `fovDeg` is vertical; WebGL clip space.
 */
export function lookAtCamera(eye, target, fovDeg, aspect, near = 0.1, far = 2000) {
	const matrixWorld = compose(eye, quatFromMatrix(lookAtRotation(eye, target)));
	const top = near * Math.tan(DEG * 0.5 * fovDeg), height = 2 * top, width = aspect * height, left = -0.5 * width;
	const right = left + width, bottom = top - height;
	const projectionMatrix = [
		2 * near / (right - left), 0, 0, 0,
		0, 2 * near / (top - bottom), 0, 0,
		(right + left) / (right - left), (top + bottom) / (top - bottom), -(far + near) / (far - near), -1,
		0, 0, (-2 * far * near) / (far - near), 0,
	];
	return { position: eye, matrixWorld, matrixWorldInverse: invert(matrixWorld), projectionMatrix };
}
/** Vector3.project(camera): normalized device coordinates. */
export const project = (camera, v) => apply(camera.projectionMatrix, apply(camera.matrixWorldInverse, v));

/* ------------------------------------------------------------ stand-ins ---- */

/** A point with the members the page's fixtures move and read (set, setScalar, copy, clone, toArray). */
export function point(x = 0, y = 0, z = 0) {
	return {
		x, y, z,
		set(x, y, z) { this.x = x; this.y = y; this.z = z; return this; },
		setScalar(s) { return this.set(s, s, s); },
		copy(p) { return this.set(p.x, p.y, p.z); },
		clone() { return point(this.x, this.y, this.z); },
		toArray() { return [this.x, this.y, this.z]; },
	};
}
/** A quaternion with the members the fixtures read (copy, clone, toArray). */
export function rotation(x = 0, y = 0, z = 0, w = 1) {
	return {
		x, y, z, w,
		copy(q) { this.x = q.x; this.y = q.y; this.z = q.z; this.w = q.w; return this; },
		clone() { return rotation(this.x, this.y, this.z, this.w); },
		toArray() { return [this.x, this.y, this.z, this.w]; },
	};
}
/**
 * A perspective lens with a view offset, as camera-optics.js drives one: setViewOffset sets the aspect to the full
 * size's ratio and enables the view; clearViewOffset disables it. The projection is not built (no test reads it).
 */
export function lens(fov = 50, aspect = 1, near = 0.1, far = 2000) {
	return {
		fov, aspect, near, far, zoom: 1, view: null, position: point(), quaternion: rotation(),
		updateProjectionMatrix() {},
		setViewOffset(fullWidth, fullHeight, x, y, width, height) {
			this.aspect = fullWidth / fullHeight;
			this.view = { ...(this.view ?? {}), enabled: true, fullWidth, fullHeight, offsetX: x, offsetY: y, width, height };
			this.updateProjectionMatrix();
		},
		clearViewOffset() {
			if (this.view !== null) this.view.enabled = false;
			this.updateProjectionMatrix();
		},
	};
}
