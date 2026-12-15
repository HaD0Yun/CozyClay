import assert from "node:assert/strict";
import { createSource } from "../src/scene-node/source.js";
import { sourceDefaults, sourceUpdate } from "../src/scene-node/source-update.js";
import { createSession } from "../src/scene-node/session.js";
import { readSceneDocument, serializeSceneDocument } from "../src/scenes.js";

function scene(id, names, offset = 0, frames = 120) {
	return createSource(({ THREE: T }) => {
		const scene = new T.Scene(), camera = new T.PerspectiveCamera(38, 16 / 9);
		for (const name of names) {
			const node = new T.Group();
			node.name = name;
			node.position.set(offset, offset, offset);
			scene.add(node);
		}
		function frame(f) { camera.position.set(f / 24, 2 + offset, 5); camera.lookAt(0, 1, 0); }
		return { id, title: id, scene, camera, frames, frame, cuts: [{ name: "A", start: 0 }, { name: "B", start: 60 }] };
	}).createDocument();
}
const original = scene("original", ["A", "B", "C"]), next = scene("original", ["A", "C", "D"], 1);
const previous = JSON.parse(JSON.stringify(sourceDefaults(original.scenes[0])));
const refresh = sourceUpdate(previous, next.scenes[0]);
const restored = readSceneDocument(serializeSceneDocument(original)).document;
const fresh = refresh(restored);
assert.equal(fresh.scenes[0].objects[0].x, 1);
assert.deepEqual(fresh.scenes[0].shotDocument.shots[1].camera, next.scenes[0].shotDocument.shots[1].camera);
assert.notDeepEqual(original.scenes[0].shotDocument.shots[1].camera, next.scenes[0].shotDocument.shots[1].camera);
const editor = createSession(original);
const root = editor.scene().objects[0];
editor.edit(row => ({ ...row, name: "Edited", objects: [{ ...root, name: "By hand", x: 12 }, { ...root, id: "custom", name: "custom", parent: "three-B" }] }));
editor.edit(row => {
	const shotDocument = structuredClone(row.shotDocument);
	shotDocument.shots[0].camera.cameraRail = null;
	return { ...row, shotDocument };
});
const manual = editor.scene().shotDocument.shots[0];
editor.store.rebase("project", refresh);
assert.equal(editor.scene().name, "Edited");
assert.deepEqual(editor.scene().objects.map(row => row.name), ["By hand", "custom", "D"]);
assert.equal(editor.scene().objects[0].x, 12);
assert.equal(editor.scene().objects[0].y, 1);
assert.equal(editor.scene().objects[1].parent, null);
assert.deepEqual(editor.scene().shotDocument.shots[0], manual);
assert.deepEqual(editor.scene().shotDocument.shots[1].camera, next.scenes[0].shotDocument.shots[1].camera);
editor.undoScene();
assert.deepEqual(editor.scene().shotDocument.shots[0].camera, next.scenes[0].shotDocument.shots[0].camera);
editor.undoScene();
assert.deepEqual(editor.scene().objects.map(row => row.name), ["A", "C", "D"]);
assert.equal(editor.scene().objects[0].x, 1);
const replacement = scene("other", ["E"], 2, 240);
editor.store.rebase("project", sourceUpdate(sourceDefaults(next.scenes[0]), replacement.scenes[0]));
editor.redoScene();
editor.redoScene();
assert.equal(editor.scene().id, "source-other");
assert.equal(editor.scene().name, "Edited");
assert.equal(editor.scene().shotDocument.frameCount, 120, "manual camera timing stays intact");
assert.deepEqual(editor.scene().objects.map(row => row.name), ["custom", "E"]);
const unrelated = scene("private", ["B"]);
assert.equal(refresh(unrelated), unrelated);
console.log("PASS scene refresh across authored cuts and objects, stable hand edits, saved state, undo and redo");
