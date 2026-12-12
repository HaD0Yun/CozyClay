import assert from 'node:assert/strict';
import { test } from 'node:test';
import { dot, lookAtCamera, normalize, project, sub, vec } from './plain-math.mjs';
import { focalMmToFov } from '../src/shot.js';
import { createSceneObject } from '../src/kernel/doc-store.js';
import { createCharacterEntry } from '../src/scenes.js';
import { createShot } from '../src/kernel/camera-kernel.js';
import { StudioSchemas, validateStudioSchema } from '../src/studio-agent-protocol.js';
import { segmentIntersectsAabb, sideOfAxis, shotGeometryFacts, GEOMETRY_FACTS_LIMITS } from '../src/studio-geometry-facts.js';

// Two characters 2 m apart on x, facing each other, and three shot cameras
// keyed on the first frame of their shots: a master and two over-the-shoulders.
const aim = (pos, at) => ({ pos, yaw: Math.atan2(-(at.x - pos.x), -(at.z - pos.z)), pitch: Math.atan2(at.y - pos.y, Math.hypot(at.x - pos.x, at.z - pos.z)), fovDeg: 40 });
const A = { x: -1, y: 1.5, z: 0 }, B = { x: 1, y: 1.5, z: 0 };
function fixture({ otsB = { x: 2, y: 1.6, z: 0.6 } } = {}) {
  const shots = [
    createShot('Master', 0, 23, [{ frame: 0, framing: aim({ x: 0, y: 1.6, z: 5 }, { x: 0, y: 1, z: 0 }) }]),
    createShot('OTS A', 24, 47, [{ frame: 24, framing: aim({ x: -2, y: 1.6, z: 0.6 }, B) }]),
    createShot('OTS B', 48, 71, [{ frame: 48, framing: aim(otsB, A) }]),
  ];
  const state = { frame: 0, frameCount: 72, objects: [], camera: null,
    characters: [createCharacterEntry({ id: 'ann', subject: 'Ann', x: -1, z: 0, rot: 90 }), createCharacterEntry({ id: 'ben', subject: 'Ben', x: 1, z: 0, rot: -90 })],
    shotDocument: { shots } };
  const ports = { bounds: ({ entity }) => ({ min: { x: entity.x - 0.25, y: entity.y ?? 0, z: entity.z - 0.15 }, max: { x: entity.x + 0.25, y: (entity.y ?? 0) + 1.8, z: entity.z + 0.15 } }) };
  return { state, ports, shots };
}

test('geometry facts: segment/box and side-of-axis helpers', () => {
  const box = { min: { x: 0, y: 0, z: 0 }, max: { x: 1, y: 1, z: 1 } };
  assert.equal(segmentIntersectsAabb({ x: -1, y: 0.5, z: 0.5 }, { x: 2, y: 0.5, z: 0.5 }, box), true, 'straight through');
  assert.equal(segmentIntersectsAabb({ x: -1, y: 2, z: 0.5 }, { x: 2, y: 2, z: 0.5 }, box), false, 'passes above');
  assert.equal(segmentIntersectsAabb({ x: -2, y: 0.5, z: 0.5 }, { x: -0.5, y: 0.5, z: 0.5 }, box), false, 'stops short of the box');
  assert.equal(segmentIntersectsAabb({ x: 0.5, y: 0.5, z: -1 }, { x: 0.5, y: 0.5, z: 0.2 }, box), true, 'ends inside the box');
  assert.equal(segmentIntersectsAabb({ x: 0.5, y: 3, z: 0.5 }, { x: 0.5, y: 3, z: 0.5 }, box), false, 'a point outside');
  assert.equal(segmentIntersectsAabb({ x: -1, y: -1, z: 0.5 }, { x: 2, y: 2, z: 0.5 }, box), true, 'diagonal through a corner region');
  const a = { x: -1, z: 0 }, b = { x: 1, z: 0 };
  assert.equal(sideOfAxis(a, b, { x: 0, z: 5 }), 'right', 'facing +x, +z is on the right');
  assert.equal(sideOfAxis(a, b, { x: 0, z: -5 }), 'left');
  assert.equal(sideOfAxis(b, a, { x: 0, z: 5 }), 'left', 'reversing the line flips the side');
  assert.equal(sideOfAxis(a, b, { x: 3, z: 0.04 }), 'on-axis', 'within 5 cm of the line');
  assert.equal(sideOfAxis(a, b, { x: 3, z: 0.06 }), 'right');
  assert.equal(sideOfAxis(a, a, { x: 0, z: 1 }), null, 'coincident subjects have no line');
});

test('geometry facts: master and both over-the-shoulders sit on one side of the line', () => {
  const { state, ports } = fixture(), facts = shotGeometryFacts(state, { ports });
  validateStudioSchema(StudioSchemas.GeometryFacts, facts);
  assert.deepEqual(facts.subjects, [{ id: 'ann', position: { x: -1, y: 0, z: 0 }, yawDeg: 90 }, { id: 'ben', position: { x: 1, y: 0, z: 0 }, yawDeg: -90 }]);
  assert.deepEqual(facts.pairs, [{ a: 'ann', b: 'ben', distanceM: 2 }]);
  assert.deepEqual(facts.shots.map(s => [s.subjectIds, s.cameraSide, s.occluders]), [[['ann', 'ben'], 'right', []], [['ann', 'ben'], 'right', []], [['ann', 'ben'], 'right', []]]);
  assert.deepEqual(facts.shots[1].camera.position, { x: -2, y: 1.6, z: 0.6 });
  assert.equal(facts.axisConsistent, true);
  // The playhead's shot reads the live camera, not its key.
  const live = fixture(); live.state.camera = { position: { x: 3, y: 1.6, z: 0.02 }, lookAt: { x: 0, y: 1, z: 0 } };
  assert.equal(shotGeometryFacts(live.state, { ports: live.ports }).shots[0].cameraSide, 'on-axis');
});

test('a cut reads the people and the things they carry at its camera frame', () => {
  const { state, ports, shots } = fixture();
  state.frame = 7;
  state.filmback = { sensorId: 'fullFrame', aspectRatio: 16 / 9 };
  const master = shots[0].cameraKeys[0].framing;
  state.camera = { position: master.pos, lookAt: { x: 0, y: 1, z: 0 }, focalMm: 35 };
  shots[1].cameraKeys = [{ frame: 32, framing: master }];
  state.objects = [{ ...createSceneObject('cube'), id: 'prop', attach: { characterId: 'ben' } }];
  const bounds = ({ entity, frame }) => {
    if (entity.id !== 'prop') return ports.bounds({ entity: frame === 32 && entity.id === 'ann' ? { ...entity, x: 0 } : entity });
    const x = frame === 32 ? 0 : 12;
    return { min: { x: x - 0.6, y: 0, z: 2 }, max: { x: x + 0.6, y: 2, z: 3 } };
  };
  const facts = shotGeometryFacts(state, { ports: { bounds } });
  validateStudioSchema(StudioSchemas.GeometryFacts, facts);
  assert.deepEqual(facts.shots.map(shot => shot.frame), [7, 32, 48]);
  const [now, later] = facts.shots;
  assert.ok(now.screen[0].x < 0);
  assert.equal(later.screen[0].x, 0);
  assert.deepEqual(now.occluders, []);
  assert.deepEqual(later.occluders, [{ subjectId: 'ann', byObjectId: 'prop' }]);
  assert.equal(state.frame, 7);
});

test('geometry facts: an over-the-shoulder across the line breaks the 180-degree rule', () => {
  const { state, ports } = fixture({ otsB: { x: 2, y: 1.6, z: -0.6 } }), facts = shotGeometryFacts(state, { ports });
  assert.deepEqual(facts.shots.map(s => s.cameraSide), ['right', 'right', 'left']);
  assert.equal(facts.axisConsistent, false);
  assert.equal(shotGeometryFacts(state, { ports, shotIds: [state.shotDocument.shots[2].id] }).axisConsistent, null, 'one sided shot has nothing to compare');
  const [master, otsA, otsB] = state.shotDocument.shots.map(s => s.id);
  assert.deepEqual(shotGeometryFacts(state, { ports, first: ['ann', otsB] }).shots.map(s => s.shotId), [otsB, master, otsA], 'named shots lead, the rest of the cut follows');
  const lone = fixture(); lone.state.characters.pop();
  assert.deepEqual(shotGeometryFacts(lone.state, { ports: lone.ports }).shots.map(s => s.cameraSide), [null, null, null], 'one character has no line');
});

test('geometry facts: a table between the master camera and Ann occludes her; riders, hidden props and enclosures do not', () => {
  const { state, ports } = fixture();
  state.objects.push({ ...createSceneObject('cube'), id: 'table', name: 'Table', x: -0.5, z: 2.5, scaleY: 2 });
  let facts = shotGeometryFacts(state, { ports });
  assert.deepEqual(facts.shots[0].occluders, [{ subjectId: 'ann', byObjectId: 'table' }]);
  assert.deepEqual(facts.shots[1].occluders, [], 'the over-the-shoulder looks past the table');
  state.objects[0] = { ...state.objects[0], hidden: true };
  assert.deepEqual(shotGeometryFacts(state, { ports }).shots[0].occluders, [], 'a hidden prop hides nothing');
  // A room set around the camera, and a prop Ann carries, are never in the way.
  state.objects = [{ ...createSceneObject('cube'), id: 'room', x: 0, z: 2, scaleX: 20, scaleY: 4, scaleZ: 20 },
    { ...createSceneObject('cube'), id: 'bag', x: -0.5, z: 2.5, scaleY: 2, attach: { characterId: 'ann', bone: null } }];
  ports.bounds = (base => input => input.entity.attach ? { min: { x: -1, y: 0, z: 2 }, max: { x: 0, y: 2, z: 3 } } : base(input))(ports.bounds);
  facts = shotGeometryFacts(state, { ports });
  assert.deepEqual(facts.shots[0].occluders, [], JSON.stringify(facts.shots[0].occluders));
});

test('geometry facts: bounded to the protocol limits', () => {
  const { state, ports } = fixture();
  state.characters = Array.from({ length: 30 }, (_, i) => createCharacterEntry({ id: `c${String(i).padStart(2, '0')}`, x: i, z: 0 }));
  state.shotDocument.shots = Array.from({ length: 12 }, (_, i) => createShot(`S${i}`, i, i, [{ frame: i, framing: aim({ x: i, y: 1.6, z: 4 }, { x: i, y: 1, z: 0 }) }]));
  const facts = shotGeometryFacts(state, { ports });
  assert.equal(facts.subjects.length, GEOMETRY_FACTS_LIMITS.subjects);
  assert.equal(facts.pairs.length, GEOMETRY_FACTS_LIMITS.pairs);
  assert.equal(facts.shots.length, GEOMETRY_FACTS_LIMITS.shots);
  assert.ok(facts.shots.every(shot => shot.screen.length === GEOMETRY_FACTS_LIMITS.subjects), 'one screen row per subject, at most the subjects limit');
  validateStudioSchema(StudioSchemas.GeometryFacts, facts);
});

// shots[].screen: where each subject is on a shot's screen. Every x and depthM is computed again with a plain camera
// built from the camera and lens the shot has: the live camera and its focal length for the shot under the playhead,
// else the shot's first key and its fovDeg.
test('geometry facts: screen places equal a camera projection through the lens of the camera the shot has', () => {
  let seed = 11;
  const rand = () => ((seed = (seed * 16807) % 2147483647) / 2147483647), between = (a, b) => a + rand() * (b - a);
  const bounds = ({ entity }) => (entity.renderer
    ? { min: { x: entity.x - 0.5, y: entity.y, z: entity.z - 0.5 }, max: { x: entity.x + 0.5, y: entity.y + 1, z: entity.z + 0.5 } }
    : { min: { x: entity.x - 0.25, y: 0, z: entity.z - 0.15 }, max: { x: entity.x + 0.25, y: 1.8, z: entity.z + 0.15 } });
  const aimOf = key => ({ x: key.pos.x - Math.sin(key.yaw) * Math.cos(key.pitch), y: key.pos.y + Math.sin(key.pitch), z: key.pos.z - Math.cos(key.yaw) * Math.cos(key.pitch) });
  let rows = 0, live = 0, keyed = 0, behind = 0;
  for (let n = 0; n < 120; n++) {
    const aspect = [16 / 9, 2.39, 4 / 3, 1][n % 4];
    const cast = Array.from({ length: 1 + (n % 3) }, (_, i) => ({ ...createCharacterEntry({ id: `c${i}`, subject: `c${i}` }), x: between(-4, 4), z: between(-4, 4) }));
    const things = Array.from({ length: n % 2 }, (_, i) => ({ ...createSceneObject('cube'), id: `o${i}`, x: between(-4, 4), y: 0, z: between(-4, 4) }));
    const framing = () => ({ pos: { x: between(-6, 6), y: between(0.3, 4), z: between(-6, 6) }, yaw: between(-Math.PI, Math.PI), pitch: between(-0.6, 0.4), fovDeg: between(14, 90) });
    // shot A has two keys with different lenses: the facts read the first when the playhead is elsewhere
    const shots = [{ ...createShot('A', 0, 47, [{ id: 'ka', frame: 0, framing: framing() }, { id: 'ka2', frame: 30, framing: framing() }]), id: 'shot-a', subjectIds: [...cast, ...things].map(e => e.id) },
      { ...createShot('B', 48, 95, [{ id: 'kb', frame: 48, framing: framing() }]), id: 'shot-b', subjectIds: cast.map(c => c.id) }];
    const camera = n % 5 === 4 ? null : { position: { x: between(-6, 6), y: between(0.3, 4), z: between(-6, 6) }, lookAt: { x: between(-1, 1), y: 1, z: between(-1, 1) }, focalMm: [18, 24, 35, 50, 85, 135][n % 6] };
    const state = { frame: n % 2 ? 10 : 60, frameCount: 144, objects: things, characters: cast, shotDocument: { shots }, camera, filmback: { sensorId: 'fullFrame', aspectRatio: aspect } };
    for (const shot of shotGeometryFacts(state, { ports: { bounds } }).shots) {
      const key = shots.find(s => s.id === shot.shotId).cameraKeys[0].framing, under = camera && (state.frame < 48 ? 'shot-a' : 'shot-b') === shot.shotId;
      const from = under ? camera : { position: key.pos, lookAt: aimOf(key) };
      const lens = lookAtCamera(vec(from.position.x, from.position.y, from.position.z), from.lookAt, under ? focalMmToFov(camera.focalMm, 'fullFrame', aspect) * 180 / Math.PI : key.fovDeg, aspect, 0.01, 10000);
      const forward = normalize(sub(from.lookAt, from.position));
      assert.deepEqual(shot.screen.map(row => row.id), shot.subjectIds, 'one row per subject of the shot');
      for (const row of shot.screen) {
        const b = bounds({ entity: [...cast, ...things].find(e => e.id === row.id) }), mid = vec((b.min.x + b.max.x) / 2, (b.min.y + b.max.y) / 2, (b.min.z + b.max.z) / 2);
        const depth = dot(sub(mid, lens.position), forward);
        assert.ok(Math.abs(row.depthM - depth) < 0.001, `case ${n} ${shot.shotId} ${row.id}: depthM ${row.depthM} against ${depth}`);
        rows++; if (under) live++; else keyed++;
        if (depth <= 0) { behind++; assert.equal('x' in row, false, 'behind the camera: no x'); continue; }
        const x = project(lens, mid).x;
        // two decimals; far off the screen (a subject beside the camera) the projection matrix itself is coarser
        assert.ok(Math.abs(row.x - x) <= 0.0051 + Math.abs(x) * 0.01, `case ${n} ${shot.shotId} ${row.id} ${under ? 'live' : 'key'}: x ${row.x} against ${x}`);
      }
    }
  }
  assert.ok(rows === 480 && live > 100 && keyed > 100 && behind > 20, `${rows} ${live} ${keyed} ${behind}`);
});

test('geometry facts: the world +x is right of a camera that looks toward -z; a camera straight down answers depth only', () => {
  const { state, ports } = fixture();
  const [ann, ben] = shotGeometryFacts(state, { ports }).shots[0].screen;
  assert.ok(ann.x < 0 && ben.x > 0 && Math.abs(ann.x + ben.x) < 1e-9, JSON.stringify([ann, ben]));
  state.shotDocument.shots = [createShot('Top', 0, 23, [{ frame: 0, framing: { pos: { x: 0, y: 8, z: 0 }, yaw: 0, pitch: -Math.PI / 2, fovDeg: 40 } }])];
  assert.deepEqual(shotGeometryFacts(state, { ports }).shots[0].screen, [{ id: 'ann', depthM: 7.1 }, { id: 'ben', depthM: 7.1 }]);
});
