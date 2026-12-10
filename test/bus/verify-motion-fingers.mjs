import assert from 'node:assert/strict';
import { test } from 'node:test';
import * as THREE from 'three';
import { motionFixture } from './motion-fixture.mjs';
import { DEFAULT_POSE } from '../../src/poses.js';
import { fingerCurl, fingerTip, solveFingerCurl } from '../../src/motion/fingers.js';
import { resolveIkRig } from '../../src/motion/ik.js';
const at = bone => bone.getWorldPosition(new THREE.Vector3());
function setup() {
  const f = motionFixture();
  f.motion.load([{ id: 'actor-a', take: null }]);
  const hook = f.renderMotion();
  // the fingers of the rig itself: the page's motion owner poses no rig any more (the finger panel reads and bends the
  // kernel's Pose mode rig); motion/fingers.js stays for motion/ik.js
  return { f, hook, state: resolveIkRig(f.rigs['actor-a']) };
}
test('fingers: both hands resolve five fingers, each bone an FK joint track', () => {
  const { f, state } = setup();
  try {
    assert.deepEqual([...state.fingers.keys()], ['leftThumb', 'leftIndex', 'leftMiddle', 'leftRing', 'leftPinky', 'rightThumb', 'rightIndex', 'rightMiddle', 'rightRing', 'rightPinky']);
    assert.equal([...state.fkJoints.values()].filter(joint => joint.track.finger).length, 30);
  } finally { f.dispose(); }
});
test('fingers: a curl bends toward the palm and reads back', () => {
  const { f, state } = setup();
  try {
    const finger = state.fingers.get('leftIndex'), tip0 = fingerTip(finger);
    const palmSide = fingerTip(state.fingers.get('leftThumb')).sub(at(finger.bones[0]));
    solveFingerCurl(finger, 0.5);
    assert.ok(Math.abs(fingerCurl(finger) - 0.5) < 1e-6);
    assert.ok(fingerTip(finger).sub(tip0).dot(palmSide) > 0, 'the tip moves to the thumb side of the knuckles');
  } finally { f.dispose(); }
});
// A keyed finger straightened by clearing the IK keys or resetting the pose: the kernel poses the rig from the document
// (cc-pose domains_motion_pose_keys.rs pose_rig rests the fingers before the keys); the page's rig is not posed.
test('fingers: setting the curl a finger reads keeps its shape, off-hinge turns included', () => {
  const { f, state } = setup();
  try {
    const finger = state.fingers.get('rightRing');
    solveFingerCurl(finger, 0.3);
    finger.bones[0].quaternion.multiply(new THREE.Quaternion().setFromAxisAngle(new THREE.Vector3(0, 0, 1), 0.17));
    finger.bones[0].updateMatrixWorld(true);
    const tip = fingerTip(finger);
    solveFingerCurl(finger, fingerCurl(finger));
    assert.ok(fingerTip(finger).distanceTo(tip) < 0.0005, 'the tip stays within 0.5 mm');
  } finally { f.dispose(); }
});
