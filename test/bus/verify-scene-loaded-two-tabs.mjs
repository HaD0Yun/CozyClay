// The scene:loaded flood (up to 1,366 rows a minute from one installation). Two Studio tabs of one origin
// share the scene document in localStorage, and each applies the other's writes (App.jsx
// subscribeToSceneDocuments -> applyExternalScene). Applying a document that opens another scene wrote the
// document back, so two tabs that changed scene at about the same time handed it to each other without end,
// and every hand-over opened a scene and sent scene:loaded. A storage event reaches only the other tabs and
// only when the value changed; the queue below delivers them in order, as a browser does.
import assert from 'node:assert/strict';
import { SCENES_STORAGE_KEY, readSceneDocument } from '../../src/scenes.js';
import { projectFixture } from './project-fixture.mjs';
import { noteSceneLoaded, projectTelemetrySeam, SCENE_LOADS_PER_MINUTE, SCENE_LOADS_PER_SESSION, SCENE_REPEAT_MS } from '../../src/domains/project-telemetry.js';
import { reset as resetSession } from '../../src/analytics-friction.js';

const a = projectFixture(), b = projectFixture();
const shared = new Map(a.storage), queue = [], tabs = { a, b };
let writer = null;
const previousStorage = globalThis.localStorage;
globalThis.localStorage = {
  getItem: key => shared.get(key) ?? null,
  removeItem: key => shared.delete(key),
  setItem(key, value) {
    const old = shared.get(key);
    shared.set(key, value);
    if (key === SCENES_STORAGE_KEY && old !== value && writer) queue.push({ to: writer === 'a' ? 'b' : 'a', value });
  },
};
const as = (name, fn) => { const prev = writer; writer = name; try { return fn(); } finally { writer = prev; } };
try {
  globalThis.__trackedEvents = [];
  // Tab b opens its second scene while tab a, still on the first, saves an edit before b's write reaches it.
  as('b', () => b.project.switchSceneDocument('scene-b'));
  as('a', () => a.project.persistScenes(a.project.snapshotActiveScene(), 'scene'));
  const opened = globalThis.__trackedEvents.filter(e => e.event === 'scene:loaded').length;
  assert.equal(opened, 1, 'the switch in tab b is one open');
  let delivered = 0;
  while (queue.length && delivered < 200) {
    const { to, value } = queue.shift();
    delivered += 1;
    as(to, () => tabs[to].project.applyExternalScene(readSceneDocument(value).document));
  }
  assert.ok(delivered < 10, `the tabs stop handing the document back and forth (${delivered} storage events)`);
  assert.equal(globalThis.__trackedEvents.filter(e => e.event === 'scene:loaded').length, opened,
    'a document applied from another tab sends no scene:loaded: that tab did not open a scene');
  console.log(`PASS two tabs on one origin settle after ${delivered} storage events and send one scene:loaded`);
} finally {
  globalThis.localStorage = previousStorage;
  delete globalThis.__trackedEvents;
  a.dispose(); b.dispose();
}

{
  let now = 0;
  const sent = [];
  const restore = projectTelemetrySeam({ capture: (event, props) => sent.push({ event, props }), now: () => now });
  try {
    resetSession();
    for (let i = 0; i < 50; i += 1) { noteSceneLoaded('scene', 'launch'); now += 1000; }
    assert.equal(sent.length, 1, 'the same scene loaded again and again from one source is one open');
    now += SCENE_REPEAT_MS;
    noteSceneLoaded('scene', 'launch');
    assert.equal(sent.length, 2, 'after a pause the same scene opened again is a new open');
    sent.length = 0;
    now += 60_000;
    for (let i = 0; i < 200; i += 1) { noteSceneLoaded(i % 2 ? 'scene' : 'scene-b', 'local'); now += 10; }
    assert.equal(sent.length, SCENE_LOADS_PER_MINUTE, 'two scenes swapped in a loop send at most the minute cap');
    now += 60_000;
    assert.equal(noteSceneLoaded('scene-c', 'local'), true, 'the next minute sends again');
    assert.equal(noteSceneLoaded('scene-d', null), false, 'no source: not an open');
    // A loop slower than the minute cap (a client loading two documents in turn, one every 2 s for 10 hours)
    // stayed under it for good: 20 rows a minute without end. One page load now holds a fixed number.
    resetSession();
    sent.length = 0;
    for (let i = 0; i < 18_000; i += 1) { noteSceneLoaded(i % 2 ? 'scene' : 'scene-b', 'local'); now += 2000; }
    assert.equal(sent.length, SCENE_LOADS_PER_SESSION, 'a page load sends at most the session cap');
    // scene_source is one of the three sources an open has; anything else (a name, a path) is not sent.
    resetSession();
    sent.length = 0;
    now += 60_000;
    for (const source of ['mcp', 'private-name', '/Users/me', '', 7, {}]) assert.equal(noteSceneLoaded('scene-e', source), false, `source ${String(source)} is not sent`);
    assert.deepEqual(sent, []);
    console.log('PASS scene:loaded cannot flood: a repeat is one open, a minute and a page load hold at most their caps');
  } finally { restore(); }
}
process.exit(0);
