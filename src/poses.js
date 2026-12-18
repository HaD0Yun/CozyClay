/**
 * Pose data for the pose studio, the panels and the agent's tools: the editable
 * joints, the bone-name matcher's normal form and the default standing pose.
 * Posing a rig with them (applyPose, capturePose and the bind and hips helpers)
 * is the kernel's: cc-pose m/poses.rs.
 */

/**
 * Ordered list of editable joints. `bone` is the canonical Mixamo name; the
 * matcher also accepts the `mixamorig:`-prefixed FBX spelling and rigs that
 * drop the prefix entirely.
 */
export const POSE_BONES = [
	{ id: "hips", bone: "mixamorigHips", label: "Hips" },
	{ id: "spine", bone: "mixamorigSpine", label: "Spine" },
	{ id: "chest", bone: "mixamorigSpine1", label: "Chest" },
	{ id: "upperChest", bone: "mixamorigSpine2", label: "Upper Chest" },
	{ id: "neck", bone: "mixamorigNeck", label: "Neck" },
	{ id: "head", bone: "mixamorigHead", label: "Head" },
	{ id: "lShoulder", bone: "mixamorigLeftShoulder", label: "L Shoulder" },
	{ id: "rShoulder", bone: "mixamorigRightShoulder", label: "R Shoulder" },
	{ id: "lArm", bone: "mixamorigLeftArm", label: "L Upper Arm" },
	{ id: "rArm", bone: "mixamorigRightArm", label: "R Upper Arm" },
	{ id: "lForeArm", bone: "mixamorigLeftForeArm", label: "L Forearm" },
	{ id: "rForeArm", bone: "mixamorigRightForeArm", label: "R Forearm" },
	{ id: "lHand", bone: "mixamorigLeftHand", label: "L Hand" },
	{ id: "rHand", bone: "mixamorigRightHand", label: "R Hand" },
	{ id: "lUpLeg", bone: "mixamorigLeftUpLeg", label: "L Thigh" },
	{ id: "rUpLeg", bone: "mixamorigRightUpLeg", label: "R Thigh" },
	{ id: "lLeg", bone: "mixamorigLeftLeg", label: "L Shin" },
	{ id: "rLeg", bone: "mixamorigRightLeg", label: "R Shin" },
	{ id: "lFoot", bone: "mixamorigLeftFoot", label: "L Foot" },
	{ id: "rFoot", bone: "mixamorigRightFoot", label: "R Foot" },
];

/** Strip every non-alphanumeric character and lowercase, so `mixamorig:LeftArm`,
 * `mixamorigLeftArm` and `LeftArm` all compare equal. */
export function normalizeBoneName(name) {
	return String(name ?? "").replace(/[^a-zA-Z0-9]/g, "").toLowerCase();
}


/**
 * The character's default standing pose.
 *
 * The pose library itself is the user's own: photographs they read in and
 * poses they save. This is not a library entry — it is the shape a character
 * spawns in and the one "Reset pose" returns to, so the rig never sits in a
 * bare T-pose just because the library is empty. `bones` maps a POSE_BONES id
 * to an [x, y, z] Euler triple in radians, a rotation delta composed onto the
 * character's rest (bind) pose, which keeps it rig-independent.
 */
export const DEFAULT_POSE = {
	id: "default",
	label: "Default",
	prompt: "standing relaxed with arms hanging naturally at their sides",
	bones: {
		lArm: [1.5632, 0.1164, -0.2889],
		rArm: [1.5632, -0.1164, 0.2889],
		lForeArm: [-0.0076, 0.0003, -0.0874],
		rForeArm: [-0.0076, -0.0003, 0.0874],
	},
};
