#!/usr/bin/env node
// #1196: a project whose stored object is off the physics fingerprint schema
// (scale 0, a negative height, more than six route marks) opens without the
// Studio protocol refusal escaping, and the Studio binding keeps working.
import assert from 'node:assert/strict';
import { decodeProject } from "../src/scene-node/project-files.js";
import { createSession } from "../src/scene-node/session.js";
import { createProjectDocument } from '../src/project.js';
import { SCENES_VERSION, createSceneDocument } from '../src/scenes.js';
import { createSceneObject } from '../src/scene-objects.js';

const route = { points: [{ x: 0, y: 0, z: 0 }, { x: 4, y: 0, z: 0 }], speed: 1, faceTravel: false, loop: false, extend: false, timing: null,
  marks: [0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8] };
const cases = [['scale 0', { scaleX: 0 }], ['height -1', { height: -1 }], ['eight route marks', { path: route }]];
for (const [label, patch] of cases) {
    const scene = { ...createSceneDocument().scenes[0], id: 'incoming', objects: [{ ...createSceneObject('cube'), id: 'stored', ...patch }] };
    const serialized = JSON.stringify(createProjectDocument({ name: 'Incoming', scenesDocument: { version: SCENES_VERSION, activeSceneId: 'incoming', scenes: [scene] } }));
    const editor = createSession(decodeProject({ file: { text: serialized } }).document);
    assert.equal(editor.scene().id, "incoming");
    const [stored] = editor.scene().objects;
    assert.ok(stored.scaleX > 0 && stored.height >= 0 && (stored.path?.marks?.length ?? 0) <= 6, `${label}: the stored object reads within the editor's limits`);
    editor.edit(row => ({ ...row, objects: [{ ...stored, x: 1 }] }));
    assert.equal(editor.scene().objects[0].x, 1);
    editor.undoScene();
    assert.deepEqual(editor.scene().objects[0], stored);
    console.log("PASS project open, edit and undo", label);
}
