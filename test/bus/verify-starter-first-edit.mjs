// #1472: the starter figure a new project gets (#1431) is the Studio's own setup. Its character.add runs as an
// automatic UI command: the figure appears, but it is no authored activity and never takes the one-shot
// craft:first_edit. The user's own add or move after it records exactly one first edit with its kind; a second
// edit records none; a returning project gets no second starter. The test sink below replaces the analytics
// send, so nothing leaves the process.
import assert from 'node:assert/strict';
import { castFixture } from './cast-fixture.mjs';
import { lastUserEditAt, startUserEdits, telemetrySeam } from '../../src/command-bus-telemetry.js';
import * as starter from '../../src/starter-figure.js';

const sent = [];
let now = 1_000_000;
const restore = telemetrySeam({ track: (event, props) => sent.push({ event, props }), now: () => now });
const firstEdits = () => sent.splice(0).filter(row => row.event.endsWith(':first_edit'));
const ok = receipt => { assert.equal(receipt?.ok, true, JSON.stringify(receipt)); return receipt; };
const castIds = c => c.scope.appContext.storeDomain('cast').read().map(entry => entry.id);

// One fixture per launch: a new editor mount starts its own first-edit boundary.
function launch() {
  // A fresh project opens on an empty cast. The fixture's stage holds two actors; the store only takes writes
  // through the bus, so a UI cast.replace empties it and a new mount boundary (startUserEdits) follows.
  const c = castFixture();
  ok(c.run('cast.replace', { characters: [] }));
  startUserEdits('craft');
  now += 10_000;
  assert.deepEqual(castIds(c), [], 'the fresh project opens with an empty cast');
  sent.length = 0;
  const sceneId = 'scene-1472', app = c.scope.appContext;
  const scenes = { metadata: () => ({ activeSceneId: sceneId }) };
  const view = { storeDomain: name => (name === 'scenes' ? scenes : app.storeDomain(name)) };
  return { c, sceneId, view };
}

// The automatic origin rides through the bus to the receipt telemetry.
{
  const { c } = launch();
  try {
    c.cast.spawnCharacter(starter.starterFigureModel('rig'), 0, 0, { automatic: true });
    assert.equal(castIds(c).length, 1, 'the automatic figure is on the stage');
    assert.deepEqual(firstEdits(), [], 'an automatic character.add takes no first edit');
    assert.equal(lastUserEditAt(), now - 10_000, 'and is no authored activity (the user\'s last edit stays the earlier one)');
  } finally { c.dispose(); }
}

// Fresh launch, no input: the starter appears, no first edit is recorded.
const { c, sceneId, view } = launch();
try {
  assert.equal(typeof starter.addStarterFigure, 'function', 'starter-figure.js adds the figure through addStarterFigure');
  const fresh = { sceneId, castStyle: 'rig' };
  assert.equal(starter.addStarterFigure(view, c.cast, fresh, false), true, 'the fresh project gets its starter');
  assert.equal(castIds(c).length, 1, 'the starter figure is on the stage');
  assert.deepEqual(firstEdits(), [], 'Studio ready with the starter and no input: no first edit');
  assert.equal(lastUserEditAt(), now - 10_000, 'the starter is not authored activity');
  assert.equal(c.scope.appContext.storeDomain('cast').read()[0].model, starter.starterFigureModel('rig'));

  // The same launch: the user's own add records exactly one first edit, object_insert; a second edit records none.
  c.cast.spawnCharacter(starter.starterFigureModel('rig'), 4, 0);
  assert.equal(castIds(c).length, 2);
  assert.deepEqual(firstEdits(), [{ event: 'craft:first_edit', props: { edit_kind: 'object_insert', definition_version: 2 } }], 'the user\'s add is the first edit');
  assert.equal(lastUserEditAt(), now, 'and counts as authored activity');
  const [starterId] = castIds(c);
  ok(c.run('character.move', { characterId: starterId, x: 2, z: 1 }));
  assert.deepEqual(firstEdits(), [], 'a second edit records no second first edit on this mount');

  // A returning project (its saved cast, or any scene the user did not just create) gets no second starter.
  assert.equal(starter.addStarterFigure(view, c.cast, fresh, false), false, 'a non-empty cast gets no starter');
  assert.equal(starter.addStarterFigure(view, c.cast, null, false), false, 'a project that was not just created gets no starter');
  assert.equal(castIds(c).length, 2, 'no second starter');
  assert.deepEqual(firstEdits(), []);
} finally { c.dispose(); }

// A move as the user's first edit after the starter: object_transform.
{
  const { c: next, sceneId: id, view: nextView } = launch();
  try {
    assert.equal(starter.addStarterFigure(nextView, next.cast, { sceneId: id, castStyle: 'rig' }, false), true);
    assert.deepEqual(firstEdits(), []);
    ok(next.run('character.move', { characterId: castIds(next)[0], x: 1, z: 0 }));
    assert.deepEqual(firstEdits().map(row => row.props.edit_kind), ['object_transform'], 'moving the starter is the user\'s first edit');
  } finally { next.dispose(); }
}
restore();
console.log('PASS starter first edit: the automatic starter takes no first edit; the user\'s add or move takes exactly one; no second starter');
