import assert from 'node:assert/strict';
import { test } from 'node:test';
import { createElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { receiptFixture } from './verify-studio-agent-protocol.mjs';
import { validateReceipt } from '../src/studio-agent-protocol.js';
import { readStudioFunction } from './bus/verify-domain-modules.mjs';
import { createShotSubjectSampler } from '../src/kernel/camera-cast.js';
import { subjectsCenter } from '../src/shot-subjects.js';
import { composePrompt, deriveShot, SUBJECT_HEIGHT_M, CUSTOM_MOVE } from '../src/shot.js';
import { promptSubjects } from '../src/kernel/cast-kernel.js';
import { promptDescription } from '../src/character-name.js';
import { resolveOverShot, heldReport, compiledSubjects } from '../src/commands/shot-held.js';
import { skeletonFor } from '../src/kernel/rig-kernel.js';
import { heldCamera, heldIssues } from '../src/kernel/motion-held.js';
import { travelSpan } from '../src/kernel/bind/camera.js';
import { bodyScale } from '../src/lowvis/studio/figure.js';
import { characterPlacement } from '../src/kernel/motion-input.js';
import { openTake, closeTake } from '../src/kernel/motion-take.js';
import { focalMmToFov } from '../src/shot.js';
import { frameDraft } from '../src/studio-agent-commands.js';
import { useShotCameraTracks } from '../src/use-shot-camera-tracks.js';
import { sampleAt } from '../src/sample-at.js';
import { createSceneObject } from '../src/kernel/doc-store.js';
import { castFixture } from './bus/cast-fixture.mjs';
import { shotsFixture } from './bus/shots-fixture.mjs';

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

function threeMemberShots() {
  const f = shotsFixture(castFixture());
  const added = f.run('character.add', { character: { id: 'actor-third', model: 'proxy-figure', x: 12, z: 0, rot: 90 } });
  assert.equal(added.ok, true, JSON.stringify(added));
  return f;
}
test('a preset honors a shot naming the third member instead of the active first member', () => {
  const f = threeMemberShots();
  try {
    assert.equal(f.run('shot.set', { id: 'shot-a', set: { subjectIds: ['actor-third'] } }).ok, true);
    const framed = f.run('shot.frame', { preset: 'mocapInteraction' });
    assert.equal(framed.ok, true, JSON.stringify(framed));
    near(f.actual.readStudioState().camera.lookAt.x, 12, 'the preset aims at the named third member');
    assert.deepEqual(f.shots.read()[0].subjectIds, ['actor-third']);
  } finally { f.dispose(); }
});

test('camera capture measures follow settings against all named members', () => {
  const f = threeMemberShots();
  try {
    assert.equal(f.run('shot.set', { id: 'shot-a', set: { subjectIds: ['actor-b', 'actor-third'] } }).ok, true);
    // the shot camera as the kernel view hands it to the page (kernel/bind/camera.js shotCamera)
    const camera = { position: { x: 5, y: 1.6, z: 0 }, fov: 40 };
    f.scope.shotCamRef.current = camera;
    Object.assign(f.scope.look.current, { yaw: -Math.PI / 2, pitch: -Math.atan2(0.25, 3) });
    const captured = f.run('shot.captureCamera', { shotId: 'shot-a' });
    assert.equal(captured.ok, true, JSON.stringify(captured));
    const follow = f.shots.read()[0].camera.followCam;
    near(follow.distance, 3, 'distance is measured from group center x8');
    near(follow.orbitOffsetDeg, -90, 'orbit is measured from the named reference heading');
  } finally { f.dispose(); }
});

test('a preset keeps hidden named references while framing the visible third member', () => {
  const f = threeMemberShots();
  try {
    const ids = ['actor-b', 'actor-third'];
    assert.equal(f.run('shot.set', { id: 'shot-a', set: { subjectIds: ids } }).ok, true);
    assert.equal(f.run('character.update', { characterId: 'actor-b', patch: { hidden: true } }).ok, true);
    const framed = f.run('shot.frame', { preset: 'mocapInteraction' });
    assert.equal(framed.ok, true, JSON.stringify(framed));
    assert.deepEqual(f.shots.read()[0].subjectIds, ids, 'temporarily hidden members remain named for when they are shown again');
  } finally { f.dispose(); }
});

function heldFixture(travelM = 0) {
  const characters = cast().map(entry => ({ ...entry, model: 'y-bot-tpose', rot: 0 }));
  const sk = skeletonFor('y-bot-tpose'), spec = { schema: 'cozyclay.motion-spec.v1', fps: 24, frames: 8, flow: false,
    keys: [{ f: 0, set: { root: [0, sk.restWorldPos[sk.index.Hips][1], 0] } }, ...(travelM ? [{ f: 7, set: { root: [0, sk.restWorldPos[sk.index.Hips][1], travelM] } }] : [])] };
  const takes = new Map(characters.map(c => [c.id, { schema: 'cozyclay.take.v3', rig: c.model, frameCount: 8, fps: 24, spec, placement: { position: [0, 0, 0], yaw: 0 } }]));
  const framing = { pos: { x: -8, y: 1.6, z: 5 }, yaw: 0, pitch: -0.1, fovDeg: 40 };
  const heldShot = { id: 'held', startFrame: 0, endFrame: 7, cameraKeys: [{ frame: 0, framing }] };
  const raw = { characters, objects: [], frameCount: 8, view: { frame: 0 }, filmback, camera: { focalMm: 35 } };
  const ports = { state: () => raw, storeDomain: () => ({ motionFor: id => takes.get(id) }) };
  const outs = characters.map(c => compiledSubjects([c.id], raw, ports, true).out);
  return { raw, ports, shot: heldShot, outs, framing };
}

test('framing and verification read the original motion without serializing playback buffers', () => {
  const { raw, ports, outs } = heldFixture(2);
  const actor = raw.characters[0], take = ports.storeDomain('motion').motionFor(actor.id);
  const rot = new Float32Array(240 * 65 * 4);
  rot.toJSON = () => assert.fail('the baked rotations crossed the kernel boundary');
  take.rot = rot;
  actor.motionTake = take;
  actor.sessionMotion = { rot };
  const compiled = compiledSubjects([actor.id], raw, ports, true);
  assert.deepEqual(compiled.out.data, outs[0].data);
  const frames = [2, 5, 7], sampled = compiledSubjects([actor.id], raw, ports, true, frames).out;
  const cam = { eye: [0, 1, 2], lookAt: [0, 1, 0] }, lens = { tanV: 0.1, aspect: 1, solids: {} };
  assert.deepEqual(sampled.data.frames.map((p, i) => p.length ? i : null).filter(i => i !== null), frames);
  assert.deepEqual(heldIssues(sampled, cam, frames, lens), heldIssues(outs[0], cam, frames, lens));
  const subjects = [{ character: characterPlacement(actor, bodyScale(actor)), take }];
  const checked = heldCamera(subjects, [], raw.frameCount, frames, { tanV: lens.tanV, aspect: lens.aspect }, cam);
  assert.deepEqual(checked.result, heldIssues(sampled, cam, frames, lens));
  assert.deepEqual(checked.span, travelSpan(sampled, frames));
  assert.ok(JSON.stringify(checked).length < 512, 'a camera check returns only issues and travel, without joint buffers');
  assert.equal(compiled.characters[0], actor);
  const { handle } = openTake(take, { model: actor.model, records: [] });
  assert.ok(handle != null);
  closeTake(handle);
  assert.equal(take.rot, rot);
});

test('a held camera fits all three installed takes rather than the first alone', () => {
  const f = heldFixture(), subjectIds = f.raw.characters.map(c => c.id);
  const resolved = resolveOverShot({ subjectIds, over: 'shot', shotId: 'held',
    framing: { intent: { size: 'wide shot', level: 'eye', view: 'front', side: 'left', focalMm: 35 } } }, { raw: f.raw, shots: [f.shot], ports: f.ports });
  const camera = resolved.args.framing.exact, cam = { eye: Object.values(camera.position), lookAt: Object.values(camera.lookAt) };
  assert.equal('out' in resolved.held, false);
  const lens = { tanV: Math.tan(focalMmToFov(camera.focalMm, filmback.sensorId, filmback.aspectRatio) / 2), aspect: filmback.aspectRatio };
  for (const out of f.outs) assert.deepEqual(heldIssues(out, cam, [0, 7], lens).outOfFrame, [], 'each real compiled body is in the held image');
});

function heldBounds(f) {
  return ({ entity }) => {
    const points = f.outs[f.raw.characters.findIndex(c => c.id === entity.id)].frames[0].s.P;
    return { min: Object.fromEntries(['x', 'y', 'z'].map((axis, i) => [axis, Math.min(...points.map(p => p[i]))])),
      max: Object.fromEntries(['x', 'y', 'z'].map((axis, i) => [axis, Math.max(...points.map(p => p[i]))])) };
  };
}

test('an ordinary medium intent fits a later high gesture before committing, with matching held evidence', () => {
  const f = heldFixture(), take = f.ports.storeDomain().motionFor('first');
  const y = take.spec.keys[0].set.root[1];
  take.spec.keys.push({ f: 7, set: { root: [0, y + 0.55, 0] } });
  const state = { ...f.raw, frame: 0, shotDocument: { shots: [f.shot] } };
  const args = { shotId: f.shot.id, subjectIds: ['first'], framing: { intent: { size: 'medium shot', level: 'eye', view: 'front', side: 'left' } } };
  const resolve = input => resolveOverShot(input, { raw: f.raw, shots: [f.shot], ports: f.ports });
  const { fitHeldAim } = resolve(args);
  const draft = fit => frameDraft({ name: 'frame_shot', args }, state, { bounds: heldBounds(f), fitHeldAim: fit });
  const start = draft().draft.camera, plan = draft(fitHeldAim), end = plan.draft.camera;
  assert.deepEqual(end.position, start.position);
  assert.deepEqual({ ...end.lookAt, y: start.lookAt.y }, start.lookAt);
  assert.equal(end.focalMm, start.focalMm);
  assert.ok(end.lookAt.y > start.lookAt.y, 'later poses can raise the aim');
  const shot = plan.draft.shotDocument.shots[0];
  assert.equal(shot.cameraKeys.length, 1);
  const { held } = heldReport(plan, shot, { raw: f.raw, ports: {} });
  assert.equal(held.aimY, end.lookAt.y, 'the check uses the fitted camera without reading poses twice');
  validateReceipt({ ...receiptFixture(), checks: { ...plan.checks, held } });
  const out = compiledSubjects(args.subjectIds, f.raw, f.ports, true).out;
  const cam = { eye: Object.values(end.position), lookAt: Object.values(end.lookAt) };
  const lens = { tanV: Math.tan(focalMmToFov(end.focalMm, filmback.sensorId, filmback.aspectRatio) / 2), aspect: filmback.aspectRatio };
  assert.deepEqual(heldIssues(out, cam, held.frames, lens), { hidden: held.hidden, outOfFrame: held.outOfFrame });
  assert.equal(resolve({ ...args, keyAtFrame: 0 }).fitHeldAim, undefined);
  assert.equal(resolve({ ...args, framing: { exact: start } }).fitHeldAim, undefined);
  assert.equal(resolve({ ...args, over: 'shot' }).fitHeldAim, undefined);
  f.shot.cameraKeys.push({ id: 'end', frame: 7, framing: f.framing });
  const moving = draft(() => assert.fail('a held fit must never change a moving camera'));
  assert.equal(moving.draft.shotDocument.shots[0].cameraKeys.length, 2);
  assert.deepEqual(moving.draft.camera, start);
});

test('a new cut can fit side motion around a chosen pose without moving an authored key', () => {
  const f = heldFixture(), take = f.ports.storeDomain().motionFor('first');
  take.spec.keys.push({ f: 7, set: { root: [1.15, take.spec.keys[0].set.root[1], 0] } });
  const args = { range: { startFrame: 0, endFrameExclusive: 8 }, keyAtFrame: 2, subjectIds: ['first'],
    framing: { intent: { size: 'medium shot', level: 'eye', view: 'front', side: 'left' } } };
  const state = { ...f.raw, frame: 0, shotDocument: { shots: [] } };
  const { fitHeldAim } = resolveOverShot(args, { raw: f.raw, shots: [], ports: f.ports });
  const frame = fit => frameDraft({ name: 'frame_shot', args }, state, { bounds: heldBounds(f), fitHeldAim: fit });
  const initial = frame().draft.camera, plan = frame(fitHeldAim), camera = plan.draft.camera;
  const [shot] = plan.draft.shotDocument.shots;
  assert.deepEqual(shot.cameraKeys.map(key => key.frame), [2]);
  const { held } = heldReport(plan, shot, { raw: f.raw, ports: {} });
  assert.ok(held.shiftM > 0 && Math.abs(camera.position.x - initial.position.x - held.shiftM) < 1e-8);
  assert.ok(Math.abs(camera.lookAt.x - initial.lookAt.x - held.shiftM) < 1e-8);
  assert.equal(camera.focalMm, initial.focalMm);
  validateReceipt({ ...receiptFixture(), checks: { ...plan.checks, held } });
  const out = compiledSubjects(args.subjectIds, f.raw, f.ports, true).out;
  const view = { eye: Object.values(camera.position), lookAt: Object.values(camera.lookAt) };
  const lens = { tanV: Math.tan(focalMmToFov(camera.focalMm, filmback.sensorId, filmback.aspectRatio) / 2), aspect: filmback.aspectRatio };
  assert.deepEqual(heldIssues(out, view, held.frames, lens), { hidden: held.hidden, outOfFrame: held.outOfFrame });
  assert.equal(resolveOverShot(args, { raw: f.raw, shots: [shot], ports: f.ports }).fitHeldAim, undefined);
  frameDraft({ name: 'frame_shot', args }, { ...state, shotDocument: { shots: [shot] } },
    { bounds: heldBounds(f), fitHeldAim: () => assert.fail('must leave an explicit key edit alone') });
});

test('only a confirmed bottom crop qualifies for a medium-shot hint', () => {
  const { raw, ports, shot, framing } = heldFixture();
  const actor = raw.characters[0], subject = { character: characterPlacement(actor, bodyScale(actor)), take: ports.storeDomain().motionFor(actor.id) };
  const frames = [0, 7], opts = { gestureRoom: true, aspect: 16 / 9, tanV: 0.35 };
  function check(x) {
    const cam = { eye: [x, 1.6, 2], lookAt: [x, 1.6, 0] };
    const { result, span } = heldCamera([subject], [], 8, frames, opts, cam);
    return heldReport({ details: { framing, heldFit: { ...result, frames, span } } }, shot, { raw, ports: {} });
  }
  const crop = check(actor.x);
  assert.deepEqual(crop.held.outOfFrame, frames);
  assert.match(crop.warning.message, /^Only the bottom edge crops joints/);
  const receipt = receiptFixture();
  validateReceipt({ ...receipt, checks: { ...receipt.checks, held: crop.held }, warnings: [crop.warning] });
  assert.match(check(actor.x + 3).warning.message, /^Held camera misses/, 'a side crop must still be reported');
});

test('whole-shot framing replaces an existing moving camera with one held key', () => {
  const f = heldFixture();
  f.shot.cameraKeys.push({ id: 'moving-end', frame: 7, framing: { ...f.framing, pos: { x: -6, y: 1.6, z: 4 } } });
  const args = { subjectIds: f.raw.characters.map(c => c.id), over: 'shot', shotId: 'held',
    framing: { intent: { size: 'wide shot', level: 'eye', view: 'front', side: 'left', focalMm: 35 } } };
  const resolved = resolveOverShot(args, { raw: f.raw, shots: [f.shot], ports: f.ports });
  const plan = frameDraft({ name: 'frame_shot', args: resolved.args }, { ...f.raw, frame: 0, shotDocument: { shots: [f.shot] } }, { bounds: heldBounds(f) });
  assert.equal(plan.draft.shotDocument.shots[0].cameraKeys.length, 1, 'over:"shot" must not leave an old endpoint moving the camera');
});

test('held-shot evidence reports an omitted third take even when the first is visible', () => {
  const f = heldFixture();
  const subjects = { subjectIds: f.raw.characters.map(c => c.id) };
  assert.deepEqual(heldReport({ details: subjects }, f.shot, f), {}, 'a preset without a resolved camera has no held checks');
  assert.deepEqual(heldReport({ details: { ...subjects, framing: f.framing } }, f.shot, { raw: f.raw, ports: {} }), {}, 'no installed takes');
  const report = heldReport({ details: { subjectIds: f.raw.characters.map(c => c.id), framing: f.framing } }, f.shot, { raw: f.raw, ports: f.ports });
  assert.ok(report.held?.outOfFrame.length > 0);
  assert.equal(report.warning?.code, 'HELD_SHOT');
  // bodies that stay in place and stand outside the frame: no camera that travels with them is named (#1453)
  assert.match(report.warning.message, /^Held camera misses \d+ out of frame of \d+ sampled frames \(checks\.held\)\.$/, report.warning.message);
});

test('the held-shot warning names the travelling camera where the subjects travel past what the frame holds', () => {
  // 30 m away from the camera in 8 frames, more than half the width the picture holds at them: the camera that moves is named (#1453)
  const f = heldFixture(-30);
  const report = heldReport({ details: { subjectIds: f.raw.characters.map(c => c.id), framing: f.framing } }, f.shot, { raw: f.raw, ports: f.ports });
  assert.match(report.warning.message, /^Held camera misses \d+ out of frame of \d+ sampled frames \(checks\.held\); over: "travel" moves with them\.$/, report.warning.message);
  // a warning message is at most 120 characters (the receipt schema): the longest, every one of 24 frames both hidden and out of frame, fits
  assert.ok(report.warning.message.replace(/misses .* of (\d+) sampled/, 'misses 24 hidden, 24 out of frame of $1 sampled').replace(/of \d+ sampled/, 'of 24 sampled').length <= 120);
  // 1 m of the same travel stays inside it: nothing to travel with
  const near = heldFixture(-1), nearReport = heldReport({ details: { subjectIds: near.raw.characters.map(c => c.id), framing: near.framing } }, near.shot, { raw: near.raw, ports: near.ports });
  assert.match(nearReport.warning.message, /\(checks\.held\)\.$/, nearReport.warning.message);
});

test('a static named neighbor does not suppress an installed take held-shot warning', () => {
  const f = heldFixture(), owner = f.ports.storeDomain();
  f.ports.storeDomain = () => ({ motionFor: id => id === 'first' ? owner.motionFor(id) : null });
  const report = heldReport({ details: { subjectIds: f.raw.characters.map(c => c.id), framing: { ...f.framing, yaw: Math.PI } } }, f.shot, { raw: f.raw, ports: f.ports });
  assert.ok(report.held?.outOfFrame.length > 0);
  assert.equal(report.warning?.code, 'HELD_SHOT');
});

test('the real generation reader gives the composer the third shot subject geometry', async () => {
  const generate = readStudioFunction('generate');
  const characters = cast().map(entry => ({ ...entry, subject: `Performer ${entry.id}` }));
  const framing = { pos: { x: 12, y: 1.6, z: 4 }, yaw: 0, pitch: 0, fovDeg: 40 };
  const activeShot = { ...shot('prompt-third', 0, 47, ['third']), camera: { mode: 'keys' }, name: 'Third' };
  const cameraSubjectsAt = createShotSubjectSampler({ characters, objects: [], shots: [activeShot], frameCount: 48, fps: 24, activeId: 'first', clipOf: () => null });
  let measured;
  const scope = { mode: 'video', activeCamera: activeShot.camera, activeShot, moveSequence: null, followTrack: null,
    cameraKeys: [{ frame: 0, framing }], subjectTrack: [{ x: -8, z: 0 }], charA: characters[0], activeChar: characters[0],
    characters, cameraSubjectsAt, subjectsCenter, deriveShot, SUBJECT_HEIGHT_M, filmback, tlFrame: 0, fovDeg: 40,
    shot: deriveShot(framing.pos, characters[0], 40 * Math.PI / 180, SUBJECT_HEIGHT_M, filmback),
    composePrompt: args => { measured = args.shot; return composePrompt(args); }, promptSubjects, promptDescription,
    environment: '', style: '', cameraMove: 'Static / locked-off', CUSTOM_MOVE, customMove: '', hasCharSheet: false, hasEnvSheet: false,
    shotAspectKey: '16:9', tlFps: 24, shotOutput: { label: '16:9' }, partColoursEnabled: false,
    captureFramingPng: () => null, captureRef: { current: null }, setResult() {}, setResultOpen() {}, setCopied() {}, setRecordedVideoName() {}, copyPrompt() {} };
  const result = await new Function('scope', `with(scope){return (${generate})();}`)(scope);
  near(measured.distance, Math.hypot(4, 0.3), 'the real composer receives the distance to x12, not active x-8');
  assert.equal(typeof result.prompt, 'string');
  assert.equal(result.subjects.length, 3);
});
