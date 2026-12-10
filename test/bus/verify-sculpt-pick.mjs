// Sculpt mode's part list (#740 S7), answered by the viewport module (cc-view handles/sculpt_pick.rs through
// src/kernel/studio-kernel.js): the part tree lists parents first, with depth, mirror and cutter.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { normalizeSculptRecipe } from '../../src/kernel/sculpt-kernel.js';
import { sculptPartTree } from '../../src/kernel/studio-kernel.js';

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

test('the part tree marks a cutter, which has no mesh to pick or move', () => {
  const rows = sculptPartTree({ parts: [{ id: 'body', shape: 'box' }, { id: 'notch', parent: 'body', op: 'subtract', shape: 'box' }] });
  assert.deepEqual(rows.map((row) => [row.id, row.cutter]), [['body', false], ['notch', true]]);
});
