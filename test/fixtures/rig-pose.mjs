// Test-side pose helpers over the kernel's rig reads (src/kernel/rig-kernel.js): the skeleton and its forward
// kinematics come from the kernel; the plain 3x3 arithmetic below only builds test poses and reads expected values.
// Vectors are [x, y, z]; matrices are row-major [[...],[...],[...]] acting on column vectors (R v); quaternions are
// [x, y, z, w]. The rotations, quatFromMat and matFromQuat are the formulas cc-motion's math.rs uses.
import { skeletonFor, fk } from "../../src/kernel/rig-kernel.js";
export { skeletonFor, fk, ensureRig, registerRig } from "../../src/kernel/rig-kernel.js";

export const add = (a, b) => [a[0] + b[0], a[1] + b[1], a[2] + b[2]];
export const sub = (a, b) => [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
export const scale = (a, s) => [a[0] * s, a[1] * s, a[2] * s];
export const dot = (a, b) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
export const cross = (a, b) => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
export const len = a => Math.hypot(a[0], a[1], a[2]);
export const dist = (a, b) => len(sub(a, b));
export function norm(a) {
	const l = len(a);
	return l > 1e-12 ? [a[0] / l, a[1] / l, a[2] / l] : [0, 0, 0];
}
const rad = d => d * Math.PI / 180;

export function mul(A, B) {
	const C = [[0, 0, 0], [0, 0, 0], [0, 0, 0]];
	for (let i = 0; i < 3; i++) for (let j = 0; j < 3; j++) C[i][j] = A[i][0] * B[0][j] + A[i][1] * B[1][j] + A[i][2] * B[2][j];
	return C;
}
export const apply = (R, v) => [R[0][0] * v[0] + R[0][1] * v[1] + R[0][2] * v[2], R[1][0] * v[0] + R[1][1] * v[1] + R[1][2] * v[2], R[2][0] * v[0] + R[2][1] * v[1] + R[2][2] * v[2]];
export const T = R => [[R[0][0], R[1][0], R[2][0]], [R[0][1], R[1][1], R[2][1]], [R[0][2], R[1][2], R[2][2]]];

export function rx(d) { const t = rad(d), c = Math.cos(t), s = Math.sin(t); return [[1, 0, 0], [0, c, -s], [0, s, c]]; }
export function ry(d) { const t = rad(d), c = Math.cos(t), s = Math.sin(t); return [[c, 0, s], [0, 1, 0], [-s, 0, c]]; }
export function rz(d) { const t = rad(d), c = Math.cos(t), s = Math.sin(t); return [[c, -s, 0], [s, c, 0], [0, 0, 1]]; }

/** Rotation by `d` degrees about axis `ax` (Rodrigues). */
export function axisRot(ax, d) {
	const [x, y, z] = norm(ax), t = rad(d), c = Math.cos(t), s = Math.sin(t), k = 1 - c;
	return [[c + x * x * k, x * y * k - z * s, x * z * k + y * s], [y * x * k + z * s, c + y * y * k, y * z * k - x * s], [z * x * k - y * s, z * y * k + x * s, c + z * z * k]];
}

export function quatFromMat(R) {
	const m00 = R[0][0], m11 = R[1][1], m22 = R[2][2], tr = m00 + m11 + m22;
	let x, y, z, w;
	if (tr > 0) { const s = 0.5 / Math.sqrt(tr + 1); w = 0.25 / s; x = (R[2][1] - R[1][2]) * s; y = (R[0][2] - R[2][0]) * s; z = (R[1][0] - R[0][1]) * s; }
	else if (m00 > m11 && m00 > m22) { const s = 2 * Math.sqrt(1 + m00 - m11 - m22); w = (R[2][1] - R[1][2]) / s; x = 0.25 * s; y = (R[0][1] + R[1][0]) / s; z = (R[0][2] + R[2][0]) / s; }
	else if (m11 > m22) { const s = 2 * Math.sqrt(1 + m11 - m00 - m22); w = (R[0][2] - R[2][0]) / s; x = (R[0][1] + R[1][0]) / s; y = 0.25 * s; z = (R[1][2] + R[2][1]) / s; }
	else { const s = 2 * Math.sqrt(1 + m22 - m00 - m11); w = (R[1][0] - R[0][1]) / s; x = (R[0][2] + R[2][0]) / s; y = (R[1][2] + R[2][1]) / s; z = 0.25 * s; }
	const l = Math.hypot(x, y, z, w);
	return [x / l, y / l, z / l, w / l];
}

export function matFromQuat([x, y, z, w]) {
	return [
		[1 - 2 * (y * y + z * z), 2 * (x * y - z * w), 2 * (x * z + y * w)],
		[2 * (x * y + z * w), 1 - 2 * (x * x + z * z), 2 * (y * z - x * w)],
		[2 * (x * z - y * w), 2 * (y * z + x * w), 1 - 2 * (x * x + y * y)],
	];
}

/** Rest pose of skeleton `sk` as a mutable world state { P, R }. */
export function restState(sk) {
	return { P: sk.restWorldPos.map(p => p.slice()), R: sk.restWorldRot.map(r => r.map(row => row.slice())) };
}

/** Rigidly rotate bone `b`'s subtree of state `s` by world rotation R about world point `pivot`. */
export function rotateSubtree(sk, s, b, pivot, R) {
	for (const j of sk.subtree[b]) {
		s.P[j] = add(pivot, apply(R, sub(s.P[j], pivot)));
		s.R[j] = mul(R, s.R[j]);
	}
}

/** World state -> per-bone local quaternions plus the hips position, the take's form. */
export function toLocal(sk, s) {
	const quats = sk.names.map((_, j) => {
		const p = sk.parent[j];
		return quatFromMat(p < 0 ? s.R[j] : mul(T(s.R[p]), s.R[j]));
	});
	return { quats, hips: s.P[sk.index.Hips].slice() };
}

/**
 * The world joints of an installed take v3 per frame, as the Studio's readers place it: the kernel's forward
 * kinematics of each frame, scaled by take.scale, turned by placement.yaw and moved to placement.position.
 * { frames: [{ s: { P, R } }], f0: 0, frameCount, fps }, or null for anything else.
 */
export function takeFrames(take) {
	if (take?.schema !== "cozyclay.take.v3" || !(take.frameCount > 0)) return null;
	const sk = skeletonFor(take.rig);
	if (!sk) return null;
	const B = take.bones.length, slot = take.bones.map(name => sk.index[name]), yaw = ry(take.placement?.yaw ?? 0), at = take.placement?.position ?? [0, 0, 0], size = take.scale ?? 1;
	const frames = [];
	for (let f = 0; f < take.frameCount; f++) {
		const quats = sk.names.map(() => [0, 0, 0, 1]);
		for (let b = 0; b < B; b++) if (slot[b] !== undefined) quats[slot[b]] = Array.from(take.rot.subarray((f * B + b) * 4, (f * B + b) * 4 + 4));
		const local = fk(sk, quats, Array.from(take.hips.subarray(f * 3, f * 3 + 3)));
		frames.push({ s: { P: local.P.map(p => p && add(at, apply(yaw, size === 1 ? p : p.map(v => v * size)))), R: local.R.map(R => R && mul(yaw, R)) } });
	}
	return { frames, f0: 0, frameCount: take.frameCount, fps: take.fps ?? 24 };
}
