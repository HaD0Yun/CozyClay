import assert from 'node:assert/strict';
import { createDocumentStore } from '../../src/document-store.js';

const store = createDocumentStore({
  owned: { objects: [{ id: 'a', x: 0 }], stage: { fog: 0 } },
  dev: true,
});
let all = 0, objectNotifications = 0, stageNotifications = 0;
const releaseAll = store.subscribe(() => all++);
const releaseObjects = store.subscribe(() => objectNotifications++, 'objects');
const releaseStage = store.subscribe(() => stageNotifications++, 'stage');
const objectsSnapshot = store.getSnapshot('objects');
const stageSnapshot = store.getSnapshot('stage');

store.recordAction('objects', () => store.write('objects', rows => rows.map(row => ({ ...row, x: 1 }))));
assert.equal(all, 1);
assert.equal(objectNotifications, 1);
assert.equal(stageNotifications, 0);
assert.notEqual(store.getSnapshot('objects'), objectsSnapshot);
assert.equal(store.getSnapshot('stage'), stageSnapshot);
assert.equal(store.getSnapshot('objects').slices.objects, store.read('objects'));

store.recordAction('stage', () => store.write('stage', { fog: 1 }));
assert.equal(all, 2);
assert.equal(objectNotifications, 1);
assert.equal(stageNotifications, 1);
assert.equal(store.getSnapshot('objects').slices.objects, store.read('objects'));
assert.notEqual(store.getSnapshot('stage'), stageSnapshot);

const calls = [];
store.recordAction('stage', () => store.write('stage', { fog: 2 }));
store.recordAction('stage', () => store.write('stage', { fog: 3 }));
store.recordAction('objects', () => store.write('objects', rows => rows.map(row => ({ ...row, x: 2 }))));
store.rebase('objects', before => {
  calls.push(before);
  return before.map(row => ({ ...row, source: true }));
});
assert.equal(calls.length, 3, 'rebase transforms each distinct slice once');
assert.equal(new Set(calls).size, calls.length);
assert.equal(store.read('objects')[0].source, true);
assert.equal(store.history().past.every(entry => entry.snapshot.objects[0].source === true), true);
assert.equal(store.history().past[1].snapshot.objects, store.history().past[2].snapshot.objects, 'cached rebases share copied slices');
assert.equal(store.history().present.snapshot.objects[0].source, true);
store.undo();
assert.equal(store.read('objects')[0].x, 1);
assert.equal(store.read('objects')[0].source, true);
store.redo();
assert.equal(store.read('objects')[0].x, 2);
assert.equal(store.read('objects')[0].source, true);

const removed = createDocumentStore({
  owned: { objects: [{ id: 'a', x: 0 }] },
  dev: true,
});
removed.recordAction('objects', () => removed.write('objects', [{ id: 'a', x: 1 }]));
removed.rebase('objects', before => before.map(row => ({ ...row, x: 0 })));
assert.equal(removed.depths().past, 0, 'rebase drops edits erased by the refreshed source');
removed.dispose();

releaseAll();
releaseObjects();
releaseStage();
store.dispose();
console.log('PASS document store scoped snapshots, notifications and rebase sharing');
