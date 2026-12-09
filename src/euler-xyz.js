// Turns as unit quaternions and XYZ Euler angles (radians), without a 3D library. The arithmetic is the renderer's
// own, operation for operation and in the same order, so a record's angles come out bit for bit as they did when
// scene-objects.js built its turns from the library's Quaternion and Euler classes:
//   quatFromEulerXYZ  = Quaternion.setFromEuler(new Euler(x, y, z, "XYZ"))
//   eulerXYZFromQuat  = Euler.setFromQuaternion(q, "XYZ") (through the rotation matrix of Matrix4.compose)
//   quatMultiply      = Quaternion.multiplyQuaternions(a, b)
//   quatConjugate     = Quaternion.invert() of a unit quaternion
//   quatFromAxisAngle = Quaternion.setFromAxisAngle(axis, angle)
// A quaternion is a plain { x, y, z, w }.

export function quatFromEulerXYZ(x, y, z) {
	const c1 = Math.cos(x / 2), c2 = Math.cos(y / 2), c3 = Math.cos(z / 2);
	const s1 = Math.sin(x / 2), s2 = Math.sin(y / 2), s3 = Math.sin(z / 2);
	return {
		x: s1 * c2 * c3 + c1 * s2 * s3,
		y: c1 * s2 * c3 - s1 * c2 * s3,
		z: c1 * c2 * s3 + s1 * s2 * c3,
		w: c1 * c2 * c3 - s1 * s2 * s3,
	};
}

export function quatMultiply(a, b) {
	return {
		x: a.x * b.w + a.w * b.x + a.y * b.z - a.z * b.y,
		y: a.y * b.w + a.w * b.y + a.z * b.x - a.x * b.z,
		z: a.z * b.w + a.w * b.z + a.x * b.y - a.y * b.x,
		w: a.w * b.w - a.x * b.x - a.y * b.y - a.z * b.z,
	};
}

export function quatConjugate(q) {
	return { x: q.x * -1, y: q.y * -1, z: q.z * -1, w: q.w };
}

export function quatFromAxisAngle(axis, angle) {
	const half = angle / 2, s = Math.sin(half);
	return { x: axis.x * s, y: axis.y * s, z: axis.z * s, w: Math.cos(half) };
}

const clamp = (value, min, max) => Math.max(min, Math.min(max, value));

/** XYZ Euler angles (radians) of a unit quaternion: the rotation matrix's m11, m12, m13, m22, m23, m32 and m33. */
export function eulerXYZFromQuat(q) {
	const { x, y, z, w } = q;
	const x2 = x + x, y2 = y + y, z2 = z + z;
	const xx = x * x2, xy = x * y2, xz = x * z2;
	const yy = y * y2, yz = y * z2, zz = z * z2;
	const wx = w * x2, wy = w * y2, wz = w * z2;
	// Matrix4.compose with a unit scale (a product by 1 is exact)
	const m11 = 1 - (yy + zz), m12 = xy - wz, m13 = xz + wy;
	const m22 = 1 - (xx + zz), m23 = yz - wx;
	const m32 = yz + wx, m33 = 1 - (xx + yy);
	const ey = Math.asin(clamp(m13, -1, 1));
	if (Math.abs(m13) < 0.9999999) return { x: Math.atan2(-m23, m33), y: ey, z: Math.atan2(-m12, m11) };
	return { x: Math.atan2(m32, m22), y: ey, z: 0 };
}
