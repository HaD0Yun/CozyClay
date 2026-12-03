#!/usr/bin/env node
// #1480: restoring the remembered project file never drops newer unsaved work.
// Save, change, reload, restore: the change survives unless the user agrees to
// discard it, and it still counts as unsaved after the reload.
import assert from 'node:assert/strict';
import { projectFixture } from './project-fixture.mjs';
import { SCENES_STORAGE_KEY } from '../../src/scenes.js';

const settle = async () => { for (let i = 0; i < 50; i += 1) await new Promise(resolve => setImmediate(resolve)); };
const file = { text: null };
const handle = {
  name: 'Heist.cclayproject',
  createWritable: async () => ({ write: async text => { file.text = text; }, close: async () => {} }),
  getFile: async () => ({ name: handle.name, text: async () => file.text, lastModified: 1 }),
};
const asked = [];
let answer = false;
globalThis.window = {
  showOpenFilePicker() {}, showSaveFilePicker: async () => handle,
  confirm: message => { asked.push(message); return answer; },
};
const dirty = f => f.project.dirtyStore.read('projectDirty');
const firstSceneName = f => JSON.parse(f.storage.get(SCENES_STORAGE_KEY)).scenes[0].name;

// The project saved to a file, then (when `change`) one unsaved rename; the browser storage at "reload".
async function savedSession(change) {
  const f = projectFixture();
  try {
    const saved = await f.run('project.save');
    assert.equal(saved.ok, true, `the project saves (${saved.code}: ${saved.message})`);
    assert.ok(file.text, 'the project file was written');
    if (change) {
      assert.equal((await f.run('scene.rename', { sceneId: 'scene', name: 'Edited' })).ok, true);
      f.project.refreshDirty();
      assert.equal(dirty(f), true, 'the rename is unsaved before the reload');
    }
    return new Map(f.storage);
  } finally { f.dispose(); }
}

const failures = [];
async function check(label, run) {
  asked.length = 0;
  try { await run(); console.log(`PASS ${label}`); }
  catch (error) { failures.push(label); console.error(`FAIL ${label}\n${error.message}`); }
}

await check('Restore after a reload keeps the unsaved change when the user declines', async () => {
  const f = projectFixture({ reloadFrom: await savedSession(true) });
  try {
    answer = false;
    await f.project.restoreStoredProject({ handle });
    await settle();
    assert.equal(firstSceneName(f), 'Edited', 'the change made after the save is gone: the file replaced it without asking');
    assert.equal(asked.length, 1, 'the user is asked before the unsaved change is discarded');
  } finally { f.dispose(); }
});

await check('the unsaved change still counts as unsaved after the reload', async () => {
  const f = projectFixture({ reloadFrom: await savedSession(true) });
  try {
    f.project.refreshDirty();
    assert.equal(dirty(f), true, 'the reloaded session differs from the saved file');
    assert.equal(f.project.matchesSavedFile(), false, 'launch must not restore the file over this session');
  } finally { f.dispose(); }
});

await check('Restore after a reload opens the file when the user agrees to discard', async () => {
  const f = projectFixture({ reloadFrom: await savedSession(true) });
  try {
    answer = true;
    await f.project.restoreStoredProject({ handle });
    await settle();
    assert.equal(asked.length, 1, 'the user was asked');
    assert.equal(firstSceneName(f), 'First', 'the saved file replaced the session');
    f.project.refreshDirty();
    assert.equal(dirty(f), false, 'the restored file is the saved state');
  } finally { f.dispose(); }
});

await check('with no unsaved change, restore opens the file without asking, as before', async () => {
  const f = projectFixture({ reloadFrom: await savedSession(false) });
  try {
    f.project.refreshDirty();
    assert.equal(dirty(f), false, 'an unchanged session is clean after the reload');
    assert.equal(f.project.matchesSavedFile(), true, 'launch may restore the file silently');
    answer = false;
    await f.project.restoreStoredProject({ handle });
    await settle();
    assert.equal(asked.length, 0, 'nothing is asked when nothing would be lost');
    assert.equal(firstSceneName(f), 'First');
  } finally { f.dispose(); }
});

if (failures.length) { console.error(`${failures.length} failed`); process.exit(1); }
console.log('project restore keeps unsaved work: ok');
process.exit(0);
