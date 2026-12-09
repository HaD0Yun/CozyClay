// A body turned on its side and lowered to the floor (solveHipsTranslateToFloor, used by range-pin.js): with the
// measured contactRadii it rests on its shoulder instead of sinking through the floor.
import * as THREE from "three";
import { resolveIkRig, createIkState, solveHipsTranslateToFloor } from "../../src/motion/ik.js";

let failures = 0;
const check = (name, cond, detail = "") => { if (cond) console.log(`PASS ${name}`); else { failures += 1; console.log(`FAIL ${name}${detail ? " — " + detail : ""}`); } };

/* The same synthetic Mixamo-spelled T-pose rig as verify-ik.mjs: hips 1.0 m up, ankles 0.10 m up, legs 0.9 m. */
function makeRig() {
	const rig = new THREE.Object3D();
	rig.scale.setScalar(0.01);
	const mk = (name, parent, x, y, z) => {
		const b = new THREE.Bone();
		b.name = name;
		b.position.set(x, y, z);
		parent.add(b);
		return b;
	};
	const hips = mk("mixamorigHips", rig, 0, 100, 0);
	const spine = mk("mixamorigSpine", hips, 0, 15, 0);
	const chest = mk("mixamorigSpine1", spine, 0, 15, 0);
	mk("mixamorigSpine2", chest, 0, 15, 0);
	const neck = mk("mixamorigNeck", chest, 0, 30, 0);
	const head = mk("mixamorigHead", neck, 0, 15, 0);
	mk("mixamorigHeadTop_End", head, 0, 20, 0);
	const lShoulder = mk("mixamorigLeftShoulder", chest, 10, 25, 0);
	const rShoulder = mk("mixamorigRightShoulder", chest, -10, 25, 0);
	const lArm = mk("mixamorigLeftArm", lShoulder, 10, -10, 0);
	const lFore = mk("mixamorigLeftForeArm", lArm, 30, 0, 0);
	mk("mixamorigLeftHand", lFore, 30, 0, 0);
	const rArm = mk("mixamorigRightArm", rShoulder, -10, -10, 0);
	const rFore = mk("mixamorigRightForeArm", rArm, -30, 0, 0);
	mk("mixamorigRightHand", rFore, -30, 0, 0);
	const lUp = mk("mixamorigLeftUpLeg", hips, 10, 0, 0);
	const lLeg = mk("mixamorigLeftLeg", lUp, 0, -45, 0);
	const lFoot = mk("mixamorigLeftFoot", lLeg, 0, -45, 0);
	mk("mixamorigLeftToeBase", lFoot, 0, -5, 12);
	const rUp = mk("mixamorigRightUpLeg", hips, -10, 0, 0);
	const rLeg = mk("mixamorigRightLeg", rUp, 0, -45, 0);
	const rFoot = mk("mixamorigRightFoot", rLeg, 0, -45, 0);
	mk("mixamorigRightToeBase", rFoot, 0, -5, 12);
	rig.updateMatrixWorld(true);
	return rig;
}

const v = () => new THREE.Vector3();
const fresh = () => { const rig = makeRig(); const { chains, fkJoints } = resolveIkRig(rig); const ik = createIkState(); ik.chains = chains; return { chains, hips: fkJoints.get("hips"), ik }; };
{
	const { chains, hips } = fresh();
	const shoulder = () => { let hit = null; hips.bone.traverse((n) => { if (!hit && n.name.endsWith("LeftArm")) hit = n; }); return hit.getWorldPosition(v()).y; };
	// the hips turned -90° about world Z, in their parent's frame
	const parent = hips.bone.parent.getWorldQuaternion(new THREE.Quaternion());
	hips.bone.quaternion.premultiply(parent).premultiply(new THREE.Quaternion().setFromAxisAngle(new THREE.Vector3(0, 0, 1), -Math.PI / 2)).premultiply(parent.clone().invert());
	hips.bone.updateMatrixWorld(true);
	const start = hips.bone.position.clone();
	solveHipsTranslateToFloor(hips, new THREE.Vector3(0, -1.2, 0), start, 0, { Hips: 0.1 });
	const sunk = shoulder();
	solveHipsTranslateToFloor(hips, new THREE.Vector3(0, -1.2, 0), start, 0, { Hips: 0.1 }, { LeftArm: 0.05, RightArm: 0.05, LeftUpLeg: 0.08, RightUpLeg: 0.08 });
	check("on its side, the pelvis alone lets the lower shoulder sink through the floor", sunk < 0, `shoulder ${sunk.toFixed(3)}`);
	check("with the measured radii the body rests on that shoulder (its radius above the floor)", Math.abs(shoulder() - 0.05) < 1e-6 && hips.bone.getWorldPosition(v()).y >= 0.1 - 1e-6, `shoulder ${shoulder().toFixed(3)} hips ${hips.bone.getWorldPosition(v()).y.toFixed(3)}`);
	void chains;
}
if (failures) { console.error(`${failures} lie-down check(s) failed`); process.exit(1); }
console.log("all PASS lie-down");
