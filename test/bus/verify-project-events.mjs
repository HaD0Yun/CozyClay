// project:save_failed, project:autosave, project:imported and edit:redone (src/domains/project-telemetry.js): each
// leaves from the real domain path with closed values only. None of them existed before: a failed save, the
// session cache write, a file brought into the project and a redo sent nothing.
import assert from 'node:assert/strict';
import { projectFixture, ok } from './project-fixture.mjs';
import { createSceneUndo } from '../../src/domains/scene-undo.js';
import { projectTelemetrySeam, saveFailureReason } from '../../src/domains/project-telemetry.js';

const events = name => globalThis.__trackedEvents.filter(({ event }) => event === name).map(({ props }) => props);
const f = projectFixture(), previousWindow = globalThis.window;
try {
  globalThis.__trackedEvents = [];
  // A save the browser refused to write.
  globalThis.window = { showSaveFilePicker() {}, showOpenFilePicker() {} };
  f.scope.projectHandleRef.current = { name: 'Heist.cclayproject', createWritable: async () => { throw Object.assign(new Error('private /Users/me'), { name: 'NotAllowedError' }); } };
  const refused = await f.run('project.save');
  assert.equal(refused.ok, false, JSON.stringify(refused));
  assert.deepEqual(events('project:save_failed'), [{ reason: 'permission' }], 'a refused write is one save_failed with its class, never the message');
  assert.equal(events('project:saved').length, 0);

  // The session cache: the first result, then each change; a repeat is not sent again.
  const real = globalThis.localStorage;
  globalThis.__trackedEvents = [];
  globalThis.localStorage = { ...real, getItem: real.getItem, removeItem: real.removeItem, setItem() { throw Object.assign(new Error('full'), { name: 'QuotaExceededError' }); } };
  f.project.persistScenes(f.project.snapshotActiveScene(), 'scene');
  f.project.persistScenes(f.project.snapshotActiveScene(), 'scene');
  globalThis.localStorage = real;
  f.project.persistScenes(f.project.snapshotActiveScene(), 'scene');
  f.project.persistScenes(f.project.snapshotActiveScene(), 'scene');
  assert.deepEqual(events('project:autosave'), [{ result: 'failed', reason: 'quota' }, { result: 'ok', reason: 'none' }]);

  // A model file brought in from the file picker, then a picture this host cannot decode.
  globalThis.__trackedEvents = [];
  const obj = 'v 0 0 0\nv 1 0 0\nv 0 1 0\nf 1 2 3\n';
  ok(await f.objects.importMesh(new File([obj], 'private-name.obj', { type: 'model/obj' })));
  assert.equal((await f.objects.importCutout(new File(['not a picture'], 'broken.png', { type: 'image/png' }))).ok, false);
  assert.deepEqual(events('project:imported'), [{ kind: 'mesh', outcome: 'ok' }, { kind: 'image', outcome: 'failed' }]);
  console.log('PASS project:save_failed, project:autosave and project:imported leave from the real domain paths, closed values only');
} finally {
  globalThis.window = previousWindow;
  delete globalThis.__trackedEvents;
  f.dispose();
}

{
  const sent = [];
  const restore = projectTelemetrySeam({ capture: (event, props) => sent.push({ event, props }) });
  try {
    const answers = [{ ok: true, status: 'redone' }, { ok: true, status: 'noop' }, { ok: false, code: 'TARGET_BUSY' }];
    const appContext = { bus: { run: () => answers.shift() }, notify() {}, shared: {} };
    const { redoScene } = createSceneUndo(appContext);
    redoScene(); redoScene(); redoScene();
    assert.deepEqual(sent, ['done', 'noop', 'refused'].map(result => ({ event: 'edit:redone', props: { result } })));
    assert.deepEqual(['missing-resources', 'resources-too-large', 'TIMEOUT', 'STALE_TARGET'].map(code => saveFailureReason({ code })),
      ['missing_resources', 'too_large', 'deadline', 'changed']);
    assert.equal(saveFailureReason({ name: 'QuotaExceededError' }), 'disk_full');
    assert.equal(saveFailureReason(new Error('private')), 'other');
    // A code or name that is also a property of every object reads as "other", never as that property.
    for (const word of ['constructor', 'toString', '__proto__', 'hasOwnProperty']) {
      assert.equal(saveFailureReason({ code: word }), 'other');
      assert.equal(saveFailureReason({ name: word }), 'other');
    }
    console.log('PASS edit:redone says done, noop or refused; save failure classes are closed');
  } finally { restore(); }
}
process.exit(0);
