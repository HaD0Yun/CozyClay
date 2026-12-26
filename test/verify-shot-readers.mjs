import assert from 'node:assert/strict';
import { test } from 'node:test';
import { createElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { useShotCameraTracks } from '../src/use-shot-camera-tracks.js';
import { sampleAt } from '../src/sample-at.js';
import { createSceneObject } from '../src/scene-objects.js';

const filmback = { sensorId: 'fullFrame', aspectRatio: 16 / 9 };
const cast = () => [
  { id: 'first', x: -8, z: 0, rot: 0, scale: 1 },
  { id: 'second', x: 4, z: 0, rot: 0, scale: 1 },
  { id: 'third', x: 12, z: 0, rot: 90, scale: 1 },
];
const shot = (id, startFrame, endFrame, subjectIds) => ({ id, startFrame, endFrame, subjectIds,
  camera: { mode: 'follow', followCam: { distance: 3 } }, cameraKeys: [] });
function tracks(characters, shots, extra = {}) {
  let result;
  function Mount() {
    result = useShotCameraTracks({ characters, shots, objects: [], frameCount: 48, fps: 24, filmback,
      activeId: 'first', motion: null, subjectId: 'first', yawDeg: 0,
      subjectTrack: Array.from({ length: 48 }, () => ({ x: -8, z: 0 })), ...extra });
    return null;
  }
  renderToStaticMarkup(createElement(Mount));
  return result;
}
const near = (actual, expected, name) => assert.ok(Math.abs(actual - expected) < 0.01, `${name}: ${actual} != ${expected}`);

test('follow cameras resolve the third, group center and active fallback independently per shot', () => {
  const result = tracks(cast(), [shot('third-shot', 0, 15, ['third']), shot('group-shot', 16, 31, ['second', 'third']), shot('active-shot', 32, 47, [])]);
  near(result[0].pos.x, 9, 'third-character yaw places the camera behind x12');
  near(result[0].pos.z, 0, 'third-character yaw is not the first character yaw');
  near(result[16].pos.x, 8, 'the group follows the mean of x4 and x12');
  near(result[16].pos.z, -3, 'the group uses its named reference heading');
  near(result[32].pos.x, -8, 'an unnamed shot follows the active member');
});

test('hidden or missing named subjects never silently follow the active member', () => {
  const characters = cast(); characters[2].hidden = true;
  const result = tracks(characters, [shot('hidden', 0, 15, ['third']), shot('missing', 16, 31, ['removed']), shot('remaining', 32, 47, ['second', 'third'])]);
  assert.equal(result[0], null);
  assert.equal(result[16], null);
  near(result[32].pos.x, 4, 'only the visible named member remains');
  assert.ok(tracks([], [shot('empty', 0, 47, [])], { activeId: null }).every(point => point === null));
});

test('a non-active third member follows its own take and its own moving parent', () => {
  const characters = cast();
  characters[2] = { ...characters[2], parent: 'carrier', sessionMotion: {
    frameCount: 3, hips: new Float32Array([0, 1, 0, 0, 1, 1, 0, 1, 2]),
  } };
  const carrier = { ...createSceneObject('cube'), id: 'carrier', x: 0, y: 0, z: 0,
    path: { points: [{ x: 0, y: 0, z: 0 }, { x: 6, y: 0, z: 0 }], faceTravel: false } };
  const result = tracks(characters, [shot('carried', 0, 47, ['third'])], { objects: [carrier] });
  near(result[0].pos.x, 9, 'the camera starts behind the third member');
  assert.ok(result.at(-1).pos.x - result[0].pos.x > 3, 'the camera travels with that member, not the idle active actor');
});

test('an explicitly world-aimed rail remains usable with no cast', () => {
  const aimed = { ...shot('world-rail', 0, 47, []), camera: { mode: 'rail',
    cameraRail: [{ x: -2, z: 4 }, { x: 2, z: 4 }], aim: { point: { x: 0, y: 1, z: 0 } }, focalMm: 35 } };
  const result = tracks([], [aimed], { activeId: null });
  near(result[0].pos.x, -2, 'an empty cast does not disable an authored world aim');
  assert.ok(result.at(-1).pos.x > 1.2);
});

test('keyed playback uses the shot anchor track without replacing the active animation subject', () => {
  const characters = cast(), center = characters[2];
  const orbit = { ...shot('orbit', 0, 48, ['third']), camera: { mode: 'keys' }, cameraKeys: [
    { frame: 0, framing: { pos: { x: 12, y: 1.6, z: 3 }, yaw: 0, pitch: 0, fovDeg: 40 } },
    { frame: 48, framing: { pos: { x: 15, y: 1.6, z: 0 }, yaw: Math.PI / 2, pitch: 0, fovDeg: 40 } },
  ] };
  const scene = { frameCount: 49, subject: characters[0], cameraAnchor: characters[0], filmback,
    subjectTrack: Array.from({ length: 49 }, () => ({ x: -8, z: 0 })),
    cameraAnchorTrack: Array.from({ length: 49 }, () => ({ x: center.x, z: center.z })) };
  const at = sampleAt(scene, orbit, 24);
  near(Math.hypot(at.camera.pos.x - 12, at.camera.pos.z), 3, 'the orbit holds its own third-character anchor');
  assert.deepEqual(at.subject, { x: -8, z: 0 }, 'the active editing layer keeps its own played root');
});
