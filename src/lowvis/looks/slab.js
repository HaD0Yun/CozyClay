// The slab look: a whole person drawn as one upright clay box, the box person of a box scene. The body under it is the
// same 17 joints every look draws; only the drawing is one cuboid. Each frame the box is the bounds of the cube look's
// drawn solids (cube.js, the launch look a slab is raised to) in the body's heading frame: turned about Y only, as wide,
// deep and tall as that drawn body, its bottom at the lowest sole and its top at the top of the head. So sitting, lying
// and bending change the box by themselves, and a raised slab is the cube figure in the same place and size.
// No facing mark (the owner's decision, 2026-12-04) and no smoothing over frames: each frame is that frame's body.
import * as THREE from "three";
import { cube } from "./cube.js";
import { DEFAULT_TINT, clayMaterial } from "./parts.js";
import { INDEX, JOINT_COUNT, REST, qRotate } from "../rig17.js";

/** The joints past the shoulders: left out of the box when `arms` is false, so arms held out do not widen it. */
const ARM = new Set(["Left", "Right"].flatMap(side => [`${side}Arm`, `${side}ForeArm`, `${side}Hand`].map(n => INDEX[n])));

/** Points the box covers, per joint, from the joint at rest: every vertex of the cube look's drawn meshes (both shapes of
 *  each hand), once each. The cube look hangs a mesh on joint group j with its geometry in rest world space. Read once. */
let CORNERS = null;
function corners() {
	if (CORNERS) return CORNERS;
	const at = Array.from({ length: JOINT_COUNT }, () => new Map());
	cube().object3D.children.forEach((group, j) => {
		for (const mesh of group.children) {
			if (!mesh.isMesh) continue;
			const a = mesh.geometry.attributes.position.array;
			for (let i = 0; i < a.length; i += 3) {
				const v = [a[i] - REST[j][0], a[i + 1] - REST[j][1], a[i + 2] - REST[j][2]];
				at[j].set(v.map(x => x.toFixed(5)).join(), v);
			}
		}
	});
	return (CORNERS = at.map(m => [...m.values()]));
}

/** The body's heading (radians about Y, 0 = facing +Z) at a frame: the hips' left-right axis laid on the floor, which
 *  stays level when the body bends forward; the hips' forward axis where that axis stands upright. */
export function headingOf(quat, q = 0) {
	const h = INDEX.Hips, hips = [quat[q + h * 4], quat[q + h * 4 + 1], quat[q + h * 4 + 2], quat[q + h * 4 + 3]];
	const left = qRotate(hips, [1, 0, 0]);
	if (Math.hypot(left[0], left[2]) > 1e-3) return Math.atan2(-left[2], left[0]);
	const front = qRotate(hips, [0, 0, 1]);
	return Math.atan2(front[0], front[2]);
}

/** `arms` (default true): whether the box covers the arms and hands as well as the head, torso and legs. `colour` is the
 *  character's own colour and, when given, the box's; else the tint. */
export function slab({ tint = DEFAULT_TINT, colour, arms = true } = {}) {
	const at = corners();
	const joints = [...Array(JOINT_COUNT).keys()].filter(j => arms || !ARM.has(j));
	const mesh = new THREE.Mesh(new THREE.BoxGeometry(1, 1, 1), clayMaterial(colour ?? tint));
	mesh.castShadow = true;
	mesh.receiveShadow = true;
	const object3D = new THREE.Group();
	object3D.add(mesh);

	function setPose(pos, quat, frame = 0) {
		const p = frame * JOINT_COUNT * 3, q = frame * JOINT_COUNT * 4;
		const yaw = headingOf(quat, q), c = Math.cos(yaw), s = Math.sin(yaw);
		// heading frame: x = the body's left (+X at rest), z = its front (+Z at rest)
		const lo = [Infinity, Infinity, Infinity], hi = [-Infinity, -Infinity, -Infinity];
		for (const j of joints) {
			const r = [quat[q + j * 4], quat[q + j * 4 + 1], quat[q + j * 4 + 2], quat[q + j * 4 + 3]];
			for (const v of at[j]) {
				const w = qRotate(r, v), x = pos[p + j * 3] + w[0], y = pos[p + j * 3 + 1] + w[1], z = pos[p + j * 3 + 2] + w[2];
				const local = [c * x - s * z, y, s * x + c * z];
				for (let k = 0; k < 3; k++) { if (local[k] < lo[k]) lo[k] = local[k]; if (local[k] > hi[k]) hi[k] = local[k]; }
			}
		}
		const mid = lo.map((v, k) => (v + hi[k]) / 2);
		mesh.scale.set(hi[0] - lo[0], hi[1] - lo[1], hi[2] - lo[2]);
		mesh.position.set(c * mid[0] + s * mid[2], mid[1], -s * mid[0] + c * mid[2]);
		mesh.rotation.set(0, yaw, 0);
	}
	return { object3D, setPose };
}
