// The low-vis figure: 17 joints. Everything here is in METRES, Y up, the figure at rest stands at the origin
// facing +Z with +X on its left (the motion3 convention). No three.js: this runs in Node and in the browser.
//
// Clip convention (clip.js): a joint's world quaternion is its rotation FROM REST. At rest every joint has the
// identity quaternion, whatever the source rig's bone axes are. So a body part drawn at rest follows its joint by
// p_world = pos[j] + rotate(quat[j], p_rest - REST[j]).
import rig from "./rig17.json" with { type: "json" };

const CM = 0.01;

/** Joint names in clip order. */
export const JOINTS = Object.freeze(rig.bones.map(b => b.name));
export const JOINT_COUNT = JOINTS.length;
export const INDEX = Object.freeze(Object.fromEntries(JOINTS.map((n, i) => [n, i])));
/** Parent joint index, -1 for Hips. Parents come before children. */
export const PARENT = Object.freeze(rig.bones.map(b => b.parent));
/** Rest world position of every joint (m). */
export const REST = Object.freeze(rig.bones.map(b => Object.freeze(b.worldPos.map(v => v * CM))));
/** Rest world position (m) of the far end of the parts that end the chain: head top, fingertips, toe tips. */
export const TIPS = Object.freeze(Object.fromEntries(Object.entries(rig.tips).map(([k, p]) => [k, Object.freeze(p.map(v => v * CM))])));
/** The source rig's rest world quaternion per joint [x,y,z,w] (Mixamo bone axes); only motion3 interop needs it. */
export const SOURCE_REST_QUAT = Object.freeze(rig.bones.map(b => Object.freeze(b.worldQuat.slice())));
/** The rig JSON in x-bot-tpose.json's shape (centimetres), for motion3's registerRig. */
