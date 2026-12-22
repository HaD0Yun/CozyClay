#!/usr/bin/env node
// #635: rig-only features refuse a capsule figure by name; rigged characters
// in the same scene keep every feature.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { characterCapabilities, kindRefusal, proxyRefusal, refuseRigOnly, capabilityRefusal, importedRefusal, CHARACTER_CAPABILITIES } from '../src/character-kind.js';
import { createCharacterEntry, PROXY_FIGURE_MODEL } from '../src/scenes.js';
import { isKo, isZh } from '../src/locale.js';

const proxy = createCharacterEntry({ id: 'p', model: PROXY_FIGURE_MODEL });
const rigged = createCharacterEntry({ id: 'r', model: 'y-bot-tpose' });

test('capabilities: all false for a capsule figure, all true for a rigged character', () => {
  assert.deepEqual(CHARACTER_CAPABILITIES, ['rig', 'ik', 'pose', 'motion']);
  assert.deepEqual({ ...characterCapabilities(proxy) }, Object.fromEntries(CHARACTER_CAPABILITIES.map(name => [name, false])));
  assert.deepEqual({ ...characterCapabilities(rigged) }, Object.fromEntries(CHARACTER_CAPABILITIES.map(name => [name, true])));
});

// an imported character (character-rig.js) by its model id: it plays takes on its own bones, but Pose mode and IK
// write the X Bot's bones and rest pose
const imported = { id: 'i', model: 'rig-0123456789abcdef-auto' };
test('capabilities: an imported character keeps its rig and motion, and has no IK or Pose mode', () => {
  assert.deepEqual({ ...characterCapabilities(imported) }, { rig: true, ik: false, pose: false, motion: true });
  assert.equal(importedRefusal('pose', false), 'Imported characters play compiled takes on their own bones - Pose mode works on the X Bot and Y Bot only.');
  assert.equal(capabilityRefusal(imported, 'pose'), importedRefusal('pose', false));
  assert.equal(capabilityRefusal(imported, 'motion'), null);
  assert.equal(capabilityRefusal(proxy, 'pose'), kindRefusal('pose', false));
  assert.equal(capabilityRefusal(rigged, 'pose'), null);
  for (const feature of ['ik', 'pose']) assert.throws(() => refuseRigOnly(imported, feature), { code: 'TARGET_NOT_READY', message: importedRefusal(feature, false), uiMessage: importedRefusal(feature, isKo) });
  assert.equal(refuseRigOnly(imported, 'motion'), undefined);
});

test('kindRefusal: exact en/ko sentences', () => {
  assert.equal(kindRefusal('Pose mode', false), 'Capsule figures have no rig - Pose mode works on rigged characters only.');
  assert.equal(kindRefusal('Pose mode', true), '캡슐 인물은 리그가 없어요 - Pose mode는 리그 인물에서만 됩니다.');
  assert.equal(kindRefusal('motion', false), 'Capsule figures have no rig - Compiled motion works on rigged characters only.');
  assert.equal(kindRefusal('motion', true), '캡슐 인물은 리그가 없어요 - 모션 컴파일는 리그 인물에서만 됩니다.');
  assert.throws(() => refuseRigOnly(proxy, 'ik'), { code: 'TARGET_NOT_READY', message: kindRefusal('ik', false), uiMessage: kindRefusal('ik', isKo) });
  assert.equal(refuseRigOnly(rigged, 'ik'), undefined);
  assert.equal(proxyRefusal(proxy, 'pose'), kindRefusal('pose', isKo, isZh));
  assert.equal(proxyRefusal(rigged, 'pose'), null);
  assert.equal(proxyRefusal(imported, 'pose'), null);
});
