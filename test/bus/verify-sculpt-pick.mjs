// sculpt-pick.js (#740 S7): the part tree lists parents first, with depth,
// mirror and cutter; an open menu or dialog owns Escape.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { normalizeSculptRecipe } from '../../src/sculpt-recipe.js';
import { overlayOwnsEscape, sculptPartTree } from '../../src/sculpt-pick.js';

const normalized = normalizeSculptRecipe({ version: 1, parts: [
	{ id: 'body', shape: 'blob', size: [1, 1, 1], position: [0, 0.5, 0], rotation: [0, 0, 0], color: '#3f5f5a' },
	{ id: 'belly', shape: 'box', size: [0.6, 0.6, 0.1], position: [0, 0.5, 0.55], rotation: [0, 0, 0], color: '#e8d7b0' },
	{ id: 'head', shape: 'blob', size: [0.6, 0.5, 0.6], position: [0, 1.2, 0], rotation: [0, 0, 0], color: '#3f5f5a' },
	{ id: 'eye', parent: 'head', mirror: true, shape: 'blob', size: [0.12, 0.12, 0.12], position: [0.15, 0.05, 0.3], rotation: [0, 0, 0], color: '#ffffff' },
	{ id: 'pupil', parent: 'eye', shape: 'blob', size: [0.05, 0.05, 0.05], position: [0, 0, 0.07], rotation: [0, 0, 0], color: '#111111' },
] });
assert.equal(normalized.ok, true, normalized.error);
const recipe = normalized.recipe;

test('the part tree lists parents before children, with depth and mirror', () => {
	assert.deepEqual(sculptPartTree(recipe).map(({ id, depth, parent, mirror }) => ({ id, depth, parent, mirror })), [
		{ id: 'body', depth: 0, parent: null, mirror: false },
		{ id: 'belly', depth: 0, parent: null, mirror: false },
		{ id: 'head', depth: 0, parent: null, mirror: false },
		{ id: 'eye', depth: 1, parent: 'head', mirror: true },
		{ id: 'pupil', depth: 2, parent: 'eye', mirror: true },
	]);
	assert.deepEqual(sculptPartTree(null), []);
});

test('an open menu or modal dialog owns Escape before the part selection', () => {
  const root = (selector) => ({ querySelector: (query) => (query.split(', ').includes(selector) ? {} : null) });
  assert.equal(overlayOwnsEscape(root('[role="menu"]')), true, 'a File/Project/viewport menu');
  assert.equal(overlayOwnsEscape(root('[role="dialog"][aria-modal="true"]')), true, 'a modal dialog');
  assert.equal(overlayOwnsEscape(root('dialog[open]')), true, 'a native dialog');
  assert.equal(overlayOwnsEscape({ querySelector: () => null }), false, 'nothing open: the part clears');
  assert.equal(overlayOwnsEscape(undefined), false, 'no document');
});

test('the part tree marks a cutter, which has no mesh to pick or move', () => {
  const rows = sculptPartTree({ parts: [{ id: 'body', shape: 'box' }, { id: 'notch', parent: 'body', op: 'subtract', shape: 'box' }] });
  assert.deepEqual(rows.map((row) => [row.id, row.cutter]), [['body', false], ['notch', true]]);
});
