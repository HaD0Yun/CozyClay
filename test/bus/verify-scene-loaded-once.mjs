// #1415: one scene:loaded per load. A starter open also ran the scene switch's own scene:loaded, so one open
// sent two rows with the same timestamp (one "local", one with the open's source). A scene switch and a
// project file open sent one row before too; they are pinned here so they stay at one.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { SCENES_VERSION } from '../../src/scenes.js';
import { projectFixture } from './project-fixture.mjs';

const f = projectFixture(), previousFetch = globalThis.fetch;
const loads = () => globalThis.__trackedEvents.filter(({ event }) => event === 'scene:loaded').map(({ props }) => props.scene_source);
try {
  globalThis.__trackedEvents = [];
  f.project.switchSceneDocument('scene-b');
  assert.deepEqual(loads(), ['local'], 'a scene switch sends one scene:loaded');

  globalThis.__trackedEvents = [];
  const scenes = f.project.snapshotActiveScene();
  f.project.applyProject({ name: 'Reopened', savedAt: Date.now(), scenesDocument: { version: SCENES_VERSION, activeSceneId: scenes[0].id, scenes } }, true);
  assert.deepEqual(loads(), ['local'], 'a project open sends one scene:loaded');
  assert.equal(globalThis.__trackedEvents.filter(({ event }) => event === 'project:opened').length, 1);

  const starter = readFileSync(new URL('../fixtures/previs-v5.cclayproject', import.meta.url), 'utf8');
  globalThis.fetch = async () => ({ ok: true, text: async () => starter });
  for (const source of ['launch', 'starter']) {
    globalThis.__trackedEvents = [];
    const opened = await f.project.openStarterScene('/scenes/fixture.cclayproject', source);
    assert.equal(opened, true, `the ${source} starter opens`);
    assert.deepEqual(loads(), [source], `a ${source} starter open sends one scene:loaded, with its own source`);
  }
  console.log('PASS one scene:loaded per scene switch, project open and starter open');
} finally {
  globalThis.fetch = previousFetch;
  delete globalThis.__trackedEvents;
  f.dispose();
}
