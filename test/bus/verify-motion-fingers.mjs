import assert from 'node:assert/strict';
import { test } from 'node:test';
import * as THREE from 'three';
import { motionFixture } from './motion-fixture.mjs';
import { DEFAULT_POSE } from '../../src/poses.js';
import { fingerCurl, fingerTip, solveFingerCurl } from '../../src/motion/fingers.js';
import { createIkState, ikBakeKeyframe } from '../../src/motion/ik.js';
import { encodeMotionKeys } from '../../src/domains/motion/motion-intent-codec.js';
const at = bone => bone.getWorldPosition(new THREE.Vector3());
function setup() {
  const f = motionFixture();
  f.motion.load([{ id: 'actor-a', take: null }]);
  const hook = f.renderMotion();
  return { f, hook, state: f.scope.ikStateRef.current };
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
test('fingers: clearing the IK keys or resetting the pose straightens a keyed finger', () => {
  for (const reset of ['clearIkKeys', 'setPose']) {
    const { f, hook } = setup();
    try {
      if (reset === 'setPose') f.run('character.setPose', { characterId: 'actor-a', pose: { ...DEFAULT_POSE, id: 'arms-up', label: 'Arms up', bones: { lArm: [0.4, 0, 0] } } });
      // a keyed finger (the finger panel's bend runs on the kernel's Pose mode; here the bend and its key are made directly)
      const finger = f.scope.ikStateRef.current.fingers.get('leftIndex');
      solveFingerCurl(finger, 1);
      for (const id of finger.trackIds) f.scope.ikStateRef.current.tracked.add(id);
      // the bake the timeline's + key makes (now the kernel's, cc-pose ikAddKeyframe): the tracked parts at frame 0
      const live = f.scope.ikStateRef.current, scratch = { ...createIkState(), tracked: new Set(live.tracked) };
      ikBakeKeyframe(live.chains, scratch, 0, live.fkJoints);
      f.run('character.setIkKey', { characterId: 'actor-a', frame: 0, tracks: encodeMotionKeys(scratch.keys)[0].tracks });
      assert.ok(hook.layer('actor-a').ikKeys.length > 0, reset + ': keyed');
      assert.ok(fingerCurl(f.scope.ikStateRef.current.fingers.get('leftIndex')) > 0.99);
      if (reset === 'clearIkKeys') f.run('character.clearIkKeys', { characterId: 'actor-a' });
      else f.run('character.setPose', { characterId: 'actor-a', pose: DEFAULT_POSE, clearMotion: true });
      assert.equal(hook.layer('actor-a').ikKeys.length, 0, reset);
      assert.ok(fingerCurl(f.scope.ikStateRef.current.fingers.get('leftIndex')) < 1e-6, reset + ': the finger is straight again');
    } finally { f.dispose(); }
  }
});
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
