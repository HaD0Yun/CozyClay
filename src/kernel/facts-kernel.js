// The model-facing fact and measure modules on the kernel view (studio-agent-commands.js, studio-geometry-facts.js,
// studio-relations.js, studio-local-frame.js, studio-lighting-check.js, stage-light-facts.js, box-person-probe.js,
// lowvis/studio/clip-load.js), in two parts:
//
// 1. The vector, rotation, camera and ray arithmetic they took from three.js (r187), written again here operation for
//    operation in the same order, so every number a model reads is the same to the last bit: Vector3, Quaternion,
//    Euler, Matrix4, PerspectiveCamera and Raycaster carry the members those modules call and no other. An instance of
//    three.js handed in (a page camera, a drawn mesh, its matrices) is read through the same fields (x, y, z, w,
//    elements, matrixWorldInverse, projectionMatrix), and a drawn mesh is tested by its own raycast, as three.js's
//    Raycaster hands it over. These modules import no three.js themselves (what they import may still).
// 2. The shot camera from the kernel's viewport session (`withSessionCamera`): with the kernel view on, no three.js
//    shot camera is mounted, so the page's state carries none (App.jsx readStudioCamera answers null); the session's
//    shot camera at the playhead stands in for it, read as App.jsx reads the mounted one.

import { fovToFocalMm } from "../shot.js";

const DEG2RAD = Math.PI / 180;
const clamp = (value, min, max) => Math.max(min, Math.min(max, value));

export class Vector3 {
	constructor(x = 0, y = 0, z = 0) { this.x = x; this.y = y; this.z = z; }
	get isVector3() { return true; }
	set(x, y, z) { this.x = x; this.y = y; this.z = z; return this; }
	clone() { return new Vector3(this.x, this.y, this.z); }
	copy(v) { this.x = v.x; this.y = v.y; this.z = v.z; return this; }
	add(v) { this.x += v.x; this.y += v.y; this.z += v.z; return this; }
	sub(v) { this.x -= v.x; this.y -= v.y; this.z -= v.z; return this; }
	subVectors(a, b) { this.x = a.x - b.x; this.y = a.y - b.y; this.z = a.z - b.z; return this; }
	addScaledVector(v, s) { this.x += v.x * s; this.y += v.y * s; this.z += v.z * s; return this; }
	multiply(v) { this.x *= v.x; this.y *= v.y; this.z *= v.z; return this; }
	multiplyScalar(scalar) { this.x *= scalar; this.y *= scalar; this.z *= scalar; return this; }
	divideScalar(scalar) { return this.multiplyScalar(1 / scalar); }
	negate() { this.x = -this.x; this.y = -this.y; this.z = -this.z; return this; }
	min(v) { this.x = Math.min(this.x, v.x); this.y = Math.min(this.y, v.y); this.z = Math.min(this.z, v.z); return this; }
	max(v) { this.x = Math.max(this.x, v.x); this.y = Math.max(this.y, v.y); this.z = Math.max(this.z, v.z); return this; }
	dot(v) { return this.x * v.x + this.y * v.y + this.z * v.z; }
	lengthSq() { return this.x * this.x + this.y * this.y + this.z * this.z; }
	length() { return Math.sqrt(this.x * this.x + this.y * this.y + this.z * this.z); }
	normalize() { return this.divideScalar(this.length() || 1); }
	distanceToSquared(v) { const dx = this.x - v.x, dy = this.y - v.y, dz = this.z - v.z; return dx * dx + dy * dy + dz * dz; }
	distanceTo(v) { return Math.sqrt(this.distanceToSquared(v)); }
	cross(v) { return this.crossVectors(this, v); }
	crossVectors(a, b) {
		const ax = a.x, ay = a.y, az = a.z;
		const bx = b.x, by = b.y, bz = b.z;
		this.x = ay * bz - az * by;
		this.y = az * bx - ax * bz;
		this.z = ax * by - ay * bx;
		return this;
	}
	applyEuler(euler) { return this.applyQuaternion(new Quaternion().setFromEuler(euler)); }
	applyQuaternion(q) {
		const vx = this.x, vy = this.y, vz = this.z;
		const qx = q.x, qy = q.y, qz = q.z, qw = q.w;
		const tx = 2 * (qy * vz - qz * vy);
		const ty = 2 * (qz * vx - qx * vz);
		const tz = 2 * (qx * vy - qy * vx);
		this.x = vx + qw * tx + qy * tz - qz * ty;
		this.y = vy + qw * ty + qz * tx - qx * tz;
		this.z = vz + qw * tz + qx * ty - qy * tx;
		return this;
	}
	applyMatrix4(m) {
		const x = this.x, y = this.y, z = this.z;
		const e = m.elements;
		const w = 1 / (e[3] * x + e[7] * y + e[11] * z + e[15]);
		this.x = (e[0] * x + e[4] * y + e[8] * z + e[12]) * w;
		this.y = (e[1] * x + e[5] * y + e[9] * z + e[13]) * w;
		this.z = (e[2] * x + e[6] * y + e[10] * z + e[14]) * w;
		return this;
	}
	transformDirection(m) {
		const x = this.x, y = this.y, z = this.z;
		const e = m.elements;
		this.x = e[0] * x + e[4] * y + e[8] * z;
		this.y = e[1] * x + e[5] * y + e[9] * z;
		this.z = e[2] * x + e[6] * y + e[10] * z;
		return this.normalize();
	}
	project(camera) { return this.applyMatrix4(camera.matrixWorldInverse).applyMatrix4(camera.projectionMatrix); }
	setFromMatrixPosition(m) { const e = m.elements; this.x = e[12]; this.y = e[13]; this.z = e[14]; return this; }
	setFromMatrixColumn(m, index) { return this.fromArray(m.elements, index * 4); }
	fromArray(array, offset = 0) { this.x = array[offset]; this.y = array[offset + 1]; this.z = array[offset + 2]; return this; }
	toArray() { return [this.x, this.y, this.z]; }
}

export class Quaternion {
	constructor(x = 0, y = 0, z = 0, w = 1) { this._x = x; this._y = y; this._z = z; this._w = w; this._onChangeCallback = () => {}; }
	get isQuaternion() { return true; }
	get x() { return this._x; }
	get y() { return this._y; }
	get z() { return this._z; }
	get w() { return this._w; }
	set(x, y, z, w) { this._x = x; this._y = y; this._z = z; this._w = w; this._onChangeCallback(); return this; }
	clone() { return new Quaternion(this._x, this._y, this._z, this._w); }
	copy(q) { this._x = q.x; this._y = q.y; this._z = q.z; this._w = q.w; this._onChangeCallback(); return this; }
	identity() { return this.set(0, 0, 0, 1); }
	setFromEuler(euler, update = true) {
		const x = euler._x, y = euler._y, z = euler._z, order = euler._order;
		const cos = Math.cos;
		const sin = Math.sin;
		const c1 = cos(x / 2);
		const c2 = cos(y / 2);
		const c3 = cos(z / 2);
		const s1 = sin(x / 2);
		const s2 = sin(y / 2);
		const s3 = sin(z / 2);
		switch (order) {
			case "XYZ":
				this._x = s1 * c2 * c3 + c1 * s2 * s3;
				this._y = c1 * s2 * c3 - s1 * c2 * s3;
				this._z = c1 * c2 * s3 + s1 * s2 * c3;
				this._w = c1 * c2 * c3 - s1 * s2 * s3;
				break;
			case "YXZ":
				this._x = s1 * c2 * c3 + c1 * s2 * s3;
				this._y = c1 * s2 * c3 - s1 * c2 * s3;
				this._z = c1 * c2 * s3 - s1 * s2 * c3;
				this._w = c1 * c2 * c3 + s1 * s2 * s3;
				break;
			case "ZXY":
				this._x = s1 * c2 * c3 - c1 * s2 * s3;
				this._y = c1 * s2 * c3 + s1 * c2 * s3;
				this._z = c1 * c2 * s3 + s1 * s2 * c3;
				this._w = c1 * c2 * c3 - s1 * s2 * s3;
				break;
			case "ZYX":
				this._x = s1 * c2 * c3 - c1 * s2 * s3;
				this._y = c1 * s2 * c3 + s1 * c2 * s3;
				this._z = c1 * c2 * s3 - s1 * s2 * c3;
				this._w = c1 * c2 * c3 + s1 * s2 * s3;
				break;
			case "YZX":
				this._x = s1 * c2 * c3 + c1 * s2 * s3;
				this._y = c1 * s2 * c3 + s1 * c2 * s3;
				this._z = c1 * c2 * s3 - s1 * s2 * c3;
				this._w = c1 * c2 * c3 - s1 * s2 * s3;
				break;
			case "XZY":
				this._x = s1 * c2 * c3 - c1 * s2 * s3;
				this._y = c1 * s2 * c3 - s1 * c2 * s3;
				this._z = c1 * c2 * s3 + s1 * s2 * c3;
				this._w = c1 * c2 * c3 + s1 * s2 * s3;
				break;
			default:
		}
		if (update === true) this._onChangeCallback();
		return this;
	}
	setFromRotationMatrix(m) {
		const te = m.elements,
			m11 = te[0], m12 = te[4], m13 = te[8],
			m21 = te[1], m22 = te[5], m23 = te[9],
			m31 = te[2], m32 = te[6], m33 = te[10],
			trace = m11 + m22 + m33;
		if (trace > 0) {
			const s = 0.5 / Math.sqrt(trace + 1.0);
			this._w = 0.25 / s;
			this._x = (m32 - m23) * s;
			this._y = (m13 - m31) * s;
			this._z = (m21 - m12) * s;
		} else if (m11 > m22 && m11 > m33) {
			const s = 2.0 * Math.sqrt(1.0 + m11 - m22 - m33);
			this._w = (m32 - m23) / s;
			this._x = 0.25 * s;
			this._y = (m12 + m21) / s;
			this._z = (m13 + m31) / s;
		} else if (m22 > m33) {
			const s = 2.0 * Math.sqrt(1.0 + m22 - m11 - m33);
			this._w = (m13 - m31) / s;
			this._x = (m12 + m21) / s;
			this._y = 0.25 * s;
			this._z = (m23 + m32) / s;
		} else {
			const s = 2.0 * Math.sqrt(1.0 + m33 - m11 - m22);
			this._w = (m21 - m12) / s;
			this._x = (m13 + m31) / s;
			this._y = (m23 + m32) / s;
			this._z = 0.25 * s;
		}
		this._onChangeCallback();
		return this;
	}
	invert() { return this.conjugate(); }
	conjugate() { this._x *= -1; this._y *= -1; this._z *= -1; this._onChangeCallback(); return this; }
	multiply(q) { return this.multiplyQuaternions(this, q); }
	premultiply(q) { return this.multiplyQuaternions(q, this); }
	multiplyQuaternions(a, b) {
		const qax = a._x, qay = a._y, qaz = a._z, qaw = a._w;
		const qbx = b._x, qby = b._y, qbz = b._z, qbw = b._w;
		this._x = qax * qbw + qaw * qbx + qay * qbz - qaz * qby;
		this._y = qay * qbw + qaw * qby + qaz * qbx - qax * qbz;
		this._z = qaz * qbw + qaw * qbz + qax * qby - qay * qbx;
		this._w = qaw * qbw - qax * qbx - qay * qby - qaz * qbz;
		this._onChangeCallback();
		return this;
	}
}

export class Euler {
	constructor(x = 0, y = 0, z = 0, order = "XYZ") { this._x = x; this._y = y; this._z = z; this._order = order; this._onChangeCallback = () => {}; }
	get isEuler() { return true; }
	get x() { return this._x; }
	get y() { return this._y; }
	get z() { return this._z; }
	get order() { return this._order; }
	set(x, y, z, order = this._order) { this._x = x; this._y = y; this._z = z; this._order = order; this._onChangeCallback(); return this; }
	/** The XYZ order only: the one the fact modules read back. */
	setFromRotationMatrix(m, order = this._order, update = true) {
		const te = m.elements;
		const m11 = te[0], m12 = te[4], m13 = te[8];
		const m22 = te[5], m23 = te[9];
		const m32 = te[6], m33 = te[10];
		if (order !== "XYZ") throw new Error(`Euler.setFromRotationMatrix: order ${order} is not ported`);
		this._y = Math.asin(clamp(m13, -1, 1));
		if (Math.abs(m13) < 0.9999999) {
			this._x = Math.atan2(-m23, m33);
			this._z = Math.atan2(-m12, m11);
		} else {
			this._x = Math.atan2(m32, m22);
			this._z = 0;
		}
		this._order = order;
		if (update === true) this._onChangeCallback();
		return this;
	}
	setFromQuaternion(q, order, update) { return this.setFromRotationMatrix(new Matrix4().makeRotationFromQuaternion(q), order, update); }
}

const ZERO = Object.freeze({ x: 0, y: 0, z: 0 }), ONE = Object.freeze({ x: 1, y: 1, z: 1 });

export class Matrix4 {
	constructor() { this.elements = [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1]; }
	get isMatrix4() { return true; }
	set(n11, n12, n13, n14, n21, n22, n23, n24, n31, n32, n33, n34, n41, n42, n43, n44) {
		const te = this.elements;
		te[0] = n11; te[4] = n12; te[8] = n13; te[12] = n14;
		te[1] = n21; te[5] = n22; te[9] = n23; te[13] = n24;
		te[2] = n31; te[6] = n32; te[10] = n33; te[14] = n34;
		te[3] = n41; te[7] = n42; te[11] = n43; te[15] = n44;
		return this;
	}
	clone() { return new Matrix4().copy(this); }
	copy(m) { const te = this.elements, me = m.elements; for (let i = 0; i < 16; i++) te[i] = me[i]; return this; }
	multiply(m) { return this.multiplyMatrices(this, m); }
	premultiply(m) { return this.multiplyMatrices(m, this); }
	multiplyMatrices(a, b) {
		const ae = a.elements;
		const be = b.elements;
		const te = this.elements;
		const a11 = ae[0], a12 = ae[4], a13 = ae[8], a14 = ae[12];
		const a21 = ae[1], a22 = ae[5], a23 = ae[9], a24 = ae[13];
		const a31 = ae[2], a32 = ae[6], a33 = ae[10], a34 = ae[14];
		const a41 = ae[3], a42 = ae[7], a43 = ae[11], a44 = ae[15];
		const b11 = be[0], b12 = be[4], b13 = be[8], b14 = be[12];
		const b21 = be[1], b22 = be[5], b23 = be[9], b24 = be[13];
		const b31 = be[2], b32 = be[6], b33 = be[10], b34 = be[14];
		const b41 = be[3], b42 = be[7], b43 = be[11], b44 = be[15];
		te[0] = a11 * b11 + a12 * b21 + a13 * b31 + a14 * b41;
		te[4] = a11 * b12 + a12 * b22 + a13 * b32 + a14 * b42;
		te[8] = a11 * b13 + a12 * b23 + a13 * b33 + a14 * b43;
		te[12] = a11 * b14 + a12 * b24 + a13 * b34 + a14 * b44;
		te[1] = a21 * b11 + a22 * b21 + a23 * b31 + a24 * b41;
		te[5] = a21 * b12 + a22 * b22 + a23 * b32 + a24 * b42;
		te[9] = a21 * b13 + a22 * b23 + a23 * b33 + a24 * b43;
		te[13] = a21 * b14 + a22 * b24 + a23 * b34 + a24 * b44;
		te[2] = a31 * b11 + a32 * b21 + a33 * b31 + a34 * b41;
		te[6] = a31 * b12 + a32 * b22 + a33 * b32 + a34 * b42;
		te[10] = a31 * b13 + a32 * b23 + a33 * b33 + a34 * b43;
		te[14] = a31 * b14 + a32 * b24 + a33 * b34 + a34 * b44;
		te[3] = a41 * b11 + a42 * b21 + a43 * b31 + a44 * b41;
		te[7] = a41 * b12 + a42 * b22 + a43 * b32 + a44 * b42;
		te[11] = a41 * b13 + a42 * b23 + a43 * b33 + a44 * b43;
		te[15] = a41 * b14 + a42 * b24 + a43 * b34 + a44 * b44;
		return this;
	}
	determinantAffine() {
		const te = this.elements;
		const n11 = te[0], n12 = te[4], n13 = te[8];
		const n21 = te[1], n22 = te[5], n23 = te[9];
		const n31 = te[2], n32 = te[6], n33 = te[10];
		return n11 * (n22 * n33 - n23 * n32) -
			n12 * (n21 * n33 - n23 * n31) +
			n13 * (n21 * n32 - n22 * n31);
	}
	invert() {
		const te = this.elements,
			n11 = te[0], n21 = te[1], n31 = te[2], n41 = te[3],
			n12 = te[4], n22 = te[5], n32 = te[6], n42 = te[7],
			n13 = te[8], n23 = te[9], n33 = te[10], n43 = te[11],
			n14 = te[12], n24 = te[13], n34 = te[14], n44 = te[15],
			t1 = n11 * n22 - n21 * n12,
			t2 = n11 * n32 - n31 * n12,
			t3 = n11 * n42 - n41 * n12,
			t4 = n21 * n32 - n31 * n22,
			t5 = n21 * n42 - n41 * n22,
			t6 = n31 * n42 - n41 * n32,
			t7 = n13 * n24 - n23 * n14,
			t8 = n13 * n34 - n33 * n14,
			t9 = n13 * n44 - n43 * n14,
			t10 = n23 * n34 - n33 * n24,
			t11 = n23 * n44 - n43 * n24,
			t12 = n33 * n44 - n43 * n34;
		const det = t1 * t12 - t2 * t11 + t3 * t10 + t4 * t9 - t5 * t8 + t6 * t7;
		if (det === 0) return this.set(0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0);
		const detInv = 1 / det;
		te[0] = (n22 * t12 - n32 * t11 + n42 * t10) * detInv;
		te[1] = (n31 * t11 - n21 * t12 - n41 * t10) * detInv;
		te[2] = (n24 * t6 - n34 * t5 + n44 * t4) * detInv;
		te[3] = (n33 * t5 - n23 * t6 - n43 * t4) * detInv;
		te[4] = (n32 * t9 - n12 * t12 - n42 * t8) * detInv;
		te[5] = (n11 * t12 - n31 * t9 + n41 * t8) * detInv;
		te[6] = (n34 * t3 - n14 * t6 - n44 * t2) * detInv;
		te[7] = (n13 * t6 - n33 * t3 + n43 * t2) * detInv;
		te[8] = (n12 * t11 - n22 * t9 + n42 * t7) * detInv;
		te[9] = (n21 * t9 - n11 * t11 - n41 * t7) * detInv;
		te[10] = (n14 * t5 - n24 * t3 + n44 * t1) * detInv;
		te[11] = (n23 * t3 - n13 * t5 - n43 * t1) * detInv;
		te[12] = (n22 * t8 - n12 * t10 - n32 * t7) * detInv;
		te[13] = (n11 * t10 - n21 * t8 + n31 * t7) * detInv;
		te[14] = (n24 * t2 - n14 * t4 - n34 * t1) * detInv;
		te[15] = (n13 * t4 - n23 * t2 + n33 * t1) * detInv;
		return this;
	}
	compose(position, quaternion, scale) {
		const te = this.elements;
		const x = quaternion.x, y = quaternion.y, z = quaternion.z, w = quaternion.w;
		const x2 = x + x, y2 = y + y, z2 = z + z;
		const xx = x * x2, xy = x * y2, xz = x * z2;
		const yy = y * y2, yz = y * z2, zz = z * z2;
		const wx = w * x2, wy = w * y2, wz = w * z2;
		const sx = scale.x, sy = scale.y, sz = scale.z;
		te[0] = (1 - (yy + zz)) * sx;
		te[1] = (xy + wz) * sx;
		te[2] = (xz - wy) * sx;
		te[3] = 0;
		te[4] = (xy - wz) * sy;
		te[5] = (1 - (xx + zz)) * sy;
		te[6] = (yz + wx) * sy;
		te[7] = 0;
		te[8] = (xz + wy) * sz;
		te[9] = (yz - wx) * sz;
		te[10] = (1 - (xx + yy)) * sz;
		te[11] = 0;
		te[12] = position.x;
		te[13] = position.y;
		te[14] = position.z;
		te[15] = 1;
		return this;
	}
	decompose(position, quaternion, scale) {
		const te = this.elements;
		position.x = te[12];
		position.y = te[13];
		position.z = te[14];
		const det = this.determinantAffine();
		if (det === 0) {
			scale.set(1, 1, 1);
			quaternion.identity();
			return this;
		}
		const v = new Vector3();
		let sx = v.set(te[0], te[1], te[2]).length();
		const sy = v.set(te[4], te[5], te[6]).length();
		const sz = v.set(te[8], te[9], te[10]).length();
		if (det < 0) sx = -sx;
		const m = this.clone();
		const invSX = 1 / sx;
		const invSY = 1 / sy;
		const invSZ = 1 / sz;
		m.elements[0] *= invSX;
		m.elements[1] *= invSX;
		m.elements[2] *= invSX;
		m.elements[4] *= invSY;
		m.elements[5] *= invSY;
		m.elements[6] *= invSY;
		m.elements[8] *= invSZ;
		m.elements[9] *= invSZ;
		m.elements[10] *= invSZ;
		quaternion.setFromRotationMatrix(m);
		scale.x = sx;
		scale.y = sy;
		scale.z = sz;
		return this;
	}
	makeRotationFromQuaternion(q) { return this.compose(ZERO, q, ONE); }
	lookAt(eye, target, up) {
		const te = this.elements;
		const z = new Vector3().subVectors(eye, target);
		if (z.lengthSq() === 0) z.z = 1;
		z.normalize();
		const x = new Vector3().crossVectors(up, z);
		if (x.lengthSq() === 0) {
			if (Math.abs(up.z) === 1) z.x += 0.0001;
			else z.z += 0.0001;
			z.normalize();
			x.crossVectors(up, z);
		}
		x.normalize();
		const y = new Vector3().crossVectors(z, x);
		te[0] = x.x; te[4] = y.x; te[8] = z.x;
		te[1] = x.y; te[5] = y.y; te[9] = z.y;
		te[2] = x.z; te[6] = y.z; te[10] = z.z;
		return this;
	}
	/** WebGL clip space, depth not reversed (the only one the fact modules project through). */
	makePerspective(left, right, top, bottom, near, far) {
		const te = this.elements;
		const x = 2 * near / (right - left);
		const y = 2 * near / (top - bottom);
		const a = (right + left) / (right - left);
		const b = (top + bottom) / (top - bottom);
		const c = -(far + near) / (far - near);
		const d = (-2 * far * near) / (far - near);
		te[0] = x; te[4] = 0; te[8] = a; te[12] = 0;
		te[1] = 0; te[5] = y; te[9] = b; te[13] = 0;
		te[2] = 0; te[6] = 0; te[10] = c; te[14] = d;
		te[3] = 0; te[7] = 0; te[11] = -1; te[15] = 0;
		return this;
	}
}

/** A perspective camera with no parent, as the fact modules make one: place, aim (lookAt or rotation), projection. */
export class PerspectiveCamera {
	constructor(fov = 50, aspect = 1, near = 0.1, far = 2000) {
		this.position = new Vector3();
		this.quaternion = new Quaternion();
		this.rotation = new Euler();
		this.rotation._onChangeCallback = () => this.quaternion.setFromEuler(this.rotation, false);
		this.scale = new Vector3(1, 1, 1);
		this.up = new Vector3(0, 1, 0);
		this.matrix = new Matrix4();
		this.matrixWorld = new Matrix4();
		this.matrixWorldInverse = new Matrix4();
		this.projectionMatrix = new Matrix4();
		this.projectionMatrixInverse = new Matrix4();
		this.matrixWorldNeedsUpdate = false;
		this.fov = fov;
		this.zoom = 1;
		this.near = near;
		this.far = far;
		this.focus = 10;
		this.aspect = aspect;
		this.view = null;
		this.filmGauge = 35;
		this.filmOffset = 0;
		this.updateProjectionMatrix();
	}
	get isPerspectiveCamera() { return true; }
	get isCamera() { return true; }
	getFilmWidth() { return this.filmGauge * Math.min(this.aspect, 1); }
	updateProjectionMatrix() {
		const near = this.near;
		let top = near * Math.tan(DEG2RAD * 0.5 * this.fov) / this.zoom;
		let height = 2 * top;
		let width = this.aspect * height;
		let left = -0.5 * width;
		const view = this.view;
		if (this.view !== null && this.view.enabled) {
			const fullWidth = view.fullWidth,
				fullHeight = view.fullHeight;
			left += view.offsetX * width / fullWidth;
			top -= view.offsetY * height / fullHeight;
			width *= view.width / fullWidth;
			height *= view.height / fullHeight;
		}
		const skew = this.filmOffset;
		if (skew !== 0) left += near * skew / this.getFilmWidth();
		this.projectionMatrix.makePerspective(left, left + width, top, top - height, near, this.far);
		this.projectionMatrixInverse.copy(this.projectionMatrix).invert();
	}
	updateMatrix() {
		this.matrix.compose(this.position, this.quaternion, this.scale);
		this.matrixWorldNeedsUpdate = true;
	}
	/** Object3D.updateMatrixWorld with no parent and no children, then the camera's view matrix (scale left out). */
	updateMatrixWorld(force) {
		this.updateMatrix();
		if (this.matrixWorldNeedsUpdate || force) {
			this.matrixWorld.copy(this.matrix);
			this.matrixWorldNeedsUpdate = false;
		}
		const position = new Vector3(), quaternion = new Quaternion(), scale = new Vector3();
		this.matrixWorld.decompose(position, quaternion, scale);
		if (scale.x === 1 && scale.y === 1 && scale.z === 1) this.matrixWorldInverse.copy(this.matrixWorld).invert();
		else this.matrixWorldInverse.compose(position, quaternion, scale.set(1, 1, 1)).invert();
	}
	updateWorldMatrix() { this.updateMatrixWorld(false); }
	lookAt(x, y, z) {
		const target = x?.isVector3 || (typeof x === "object" && x !== null) ? new Vector3(x.x, x.y, x.z) : new Vector3(x, y, z);
		this.updateWorldMatrix(true, false);
		const position = new Vector3().setFromMatrixPosition(this.matrixWorld);
		this.quaternion.setFromRotationMatrix(new Matrix4().lookAt(position, target, this.up));
	}
	getWorldDirection(target) {
		this.updateWorldMatrix(true, false);
		const e = this.matrixWorld.elements;
		return target.set(e[8], e[9], e[10]).normalize().negate();
	}
	clone() {
		const copy = new PerspectiveCamera(this.fov, this.aspect, this.near, this.far);
		copy.position.copy(this.position); copy.quaternion.copy(this.quaternion); copy.scale.copy(this.scale); copy.up.copy(this.up);
		copy.rotation.set(this.rotation.x, this.rotation.y, this.rotation.z, this.rotation.order);
		copy.quaternion.copy(this.quaternion);
		copy.matrix.copy(this.matrix); copy.matrixWorld.copy(this.matrixWorld); copy.matrixWorldInverse.copy(this.matrixWorldInverse);
		copy.zoom = this.zoom; copy.focus = this.focus; copy.filmGauge = this.filmGauge; copy.filmOffset = this.filmOffset;
		copy.view = this.view === null ? null : Object.assign({}, this.view);
		copy.projectionMatrix.copy(this.projectionMatrix); copy.projectionMatrixInverse.copy(this.projectionMatrixInverse);
		return copy;
	}
}

/** Layers of a raycaster: layer 0 only (Layers.test reads `mask`). */
class Layers {
	constructor() { this.mask = 1 | 0; }
	test(layers) { return (this.mask & layers.mask) !== 0; }
}
const ascSort = (a, b) => a.distance - b.distance;
function intersect(object, raycaster, intersects, recursive) {
	let propagate = true;
	if (object.layers.test(raycaster.layers)) {
		const result = object.raycast(raycaster, intersects);
		if (result === false) propagate = false;
	}
	if (propagate === true && recursive === true) {
		const children = object.children;
		for (let i = 0, l = children.length; i < l; i++) intersect(children[i], raycaster, intersects, true);
	}
}
/** The raycaster's ray: what a drawn object's own raycast reads of it (Mesh: origin, direction; SkinnedMesh and
 * InstancedMesh: intersectsSphere first). */
class Ray {
	constructor(origin = new Vector3(), direction = new Vector3(0, 0, -1)) { this.origin = origin; this.direction = direction; }
	set(origin, direction) { this.origin.copy(origin); this.direction.copy(direction); return this; }
	copy(ray) { this.origin.copy(ray.origin); this.direction.copy(ray.direction); return this; }
	clone() { return new Ray().copy(this); }
	at(t, target) { return target.copy(this.origin).addScaledVector(this.direction, t); }
	distanceSqToPoint(point) {
		const v = new Vector3();
		const directionDistance = v.subVectors(point, this.origin).dot(this.direction);
		if (directionDistance < 0) return this.origin.distanceToSquared(point);
		v.copy(this.origin).addScaledVector(this.direction, directionDistance);
		return v.distanceToSquared(point);
	}
	intersectsSphere(sphere) {
		if (sphere.radius < 0) return false;
		return this.distanceSqToPoint(sphere.center) <= (sphere.radius * sphere.radius);
	}
}
/** A raycaster over a drawn scene's meshes: each mesh tests the ray with its own raycast, as Raycaster.intersectObject
 * (s) hands it over, and the hits are sorted nearest first. Its ray is the origin and the unit direction. */
export class Raycaster {
	constructor(origin, direction, near = 0, far = Infinity) {
		this.ray = new Ray(origin ? new Vector3(origin.x, origin.y, origin.z) : new Vector3(), direction ? new Vector3(direction.x, direction.y, direction.z) : new Vector3(0, 0, -1));
		this.near = near;
		this.far = far;
		this.camera = null;
		this.layers = new Layers();
		this.params = { Mesh: {}, Line: { threshold: 1 }, LOD: {}, Points: { threshold: 1 }, Sprite: {} };
	}
	set(origin, direction) { this.ray.set(origin, direction); }
	intersectObject(object, recursive = true, intersects = []) {
		intersect(object, this, intersects, recursive);
		intersects.sort(ascSort);
		return intersects;
	}
	intersectObjects(objects, recursive = true, intersects = []) {
		for (let i = 0, l = objects.length; i < l; i++) intersect(objects[i], this, intersects, recursive);
		intersects.sort(ascSort);
		return intersects;
	}
}

// ---- 2. the shot camera from the kernel session ----

/** How many fact reads took the shot camera from the kernel session (a QA count; the page-facts measure reads it). */
const counts = { sessionCamera: 0 };
export const factsKernelCounts = () => ({ ...counts });

/**
 * The studio camera App.jsx readStudioCamera makes of the mounted shot camera ({ position, lookAt, focalMm, sensorId,
 * slate }), made of the kernel viewport session's shot camera (globalThis.__cozyclayKernelView, view-shadow.js), or
 * null when no session is open. lookAt is one metre along the camera's view direction (its -z turned by its
 * quaternion), as forwardFrom(yaw, pitch) puts it on the page.
 */
export function sessionShotCamera(filmback) {
	const shot = globalThis.__cozyclayKernelView?.camera?.("shot");
	if (!shot || !(shot.fov > 0)) return null;
	const [x, y, z] = shot.position.toArray(), [qx, qy, qz, qw] = shot.quaternion.toArray();
	if (![x, y, z, qx, qy, qz, qw].every(Number.isFinite)) return null;
	const position = { x, y, z }, direction = new Vector3(0, 0, -1).applyQuaternion(new Quaternion(qx, qy, qz, qw));
	return { position, lookAt: { x: position.x + direction.x, y: position.y + direction.y, z: position.z + direction.z },
		focalMm: fovToFocalMm(shot.fov * Math.PI / 180, filmback?.sensorId, filmback?.aspectRatio), sensorId: filmback?.sensorId, slate: "Shot camera" };
}

/** `state` with the session's shot camera when it carries none and a kernel session is open; else `state` itself. */
export function withSessionCamera(state) {
	if (!state || state.camera) return state;
	const camera = sessionShotCamera(state.filmback);
	if (!camera) return state;
	counts.sessionCamera++;
	globalThis.__cozyclayFactsKernel = { sessionCamera: counts.sessionCamera };
	return { ...state, camera };
}
