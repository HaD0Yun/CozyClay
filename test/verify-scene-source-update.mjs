import assert from "node:assert/strict";
import { createSource } from "../src/scene-node/source.js";
import { sourceDefaults, sourceUpdate } from "../src/scene-node/source-update.js";
import { createSession } from "../src/scene-node/session.js";
import { appendShotGrowingTake, cutAtFrame } from "../src/cuts.js";
import { readSceneDocument, serializeSceneDocument } from "../src/scenes.js";

function scene(id, names, offset = 0, frames = 120, cuts = [{ name: "A", start: 0 }, { name: "B", start: 60 }]) {
	return createSource(({ THREE: T }) => {
		const scene = new T.Scene(), camera = new T.PerspectiveCamera(38, 16 / 9);
		for (const name of names) {
			const node = new T.Group();
			node.name = name;
			node.position.set(offset, offset, offset);
			scene.add(node);
		}
		function frame(f) { camera.position.set(f / 24, 2 + offset, 5 + offset); camera.lookAt(0, 1, 0); }
		return { id, title: id, scene, camera, frames, frame, cuts };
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
assert.equal(editor.scene().shotDocument.frameCount, 240, "camera-only edit lets new module length apply");
assert.equal(editor.scene().shotDocument.shots[0].camera.cameraRail, null, "hand-edited camera survives length change");
assert.equal(editor.scene().shotDocument.shots[1].endFrame, 239);
assert.deepEqual(editor.scene().objects.map(row => row.name), ["custom", "E"]);
const unrelated = scene("private", ["B"]);
assert.equal(refresh(unrelated), unrelated);

// authored-scenes-1: adding or splitting a shot still lets untouched cuts follow module camera, cuts, and length.
{
	const base = scene("film", ["Runner"], 0, 240, [{ name: "Wide", start: 0 }, { name: "Close", start: 120 }]);
	const defaults = JSON.parse(JSON.stringify(sourceDefaults(base.scenes[0])));
	const movedCam = scene("film", ["Runner"], 2, 240, [{ name: "Wide", start: 0 }, { name: "Close", start: 120 }]);
	const framing = base.scenes[0].shotDocument.shots[0].cameraKeys[0].framing;

	// Added shot at end (appendShotGrowingTake)
	const edAdd = createSession(base);
	edAdd.edit(row => ({ ...row, shotDocument: { ...row.shotDocument, ...appendShotGrowingTake(row.shotDocument.shots, row.shotDocument.frameCount, framing, 28800) } }));
	assert.equal(edAdd.scene().shotDocument.shots.length, 3);
	edAdd.store.rebase("project", sourceUpdate(defaults, movedCam.scenes[0]));
	assert.equal(edAdd.scene().shotDocument.shots.length, 3);
	assert.deepEqual(edAdd.scene().shotDocument.shots[1].cameraKeys[0].framing, movedCam.scenes[0].shotDocument.shots[1].cameraKeys[0].framing);
	// Undo removes only the hand-added shot while keeping the agent's camera update.
	edAdd.undoScene();
	assert.equal(edAdd.scene().shotDocument.shots.length, 2);
	assert.deepEqual(edAdd.scene().shotDocument.shots[1].cameraKeys[0].framing, movedCam.scenes[0].shotDocument.shots[1].cameraKeys[0].framing);
	edAdd.redoScene();
	// Agent adds a cut and grows length after user added a shot.
	const withThirdAndLong = scene("film", ["Runner"], 3, 480, [{ name: "Wide", start: 0 }, { name: "Close", start: 120 }, { name: "Third", start: 200 }]);
	const afterGrow = sourceUpdate(sourceDefaults(movedCam.scenes[0]), withThirdAndLong.scenes[0])(edAdd.read());
	assert.deepEqual(afterGrow.scenes[0].shotDocument.shots.map(s => [s.name, s.startFrame, s.endFrame]), [
		["Wide", 0, 119], ["Close", 120, 199], ["Third", 200, 479], ["Shot 3", 480, 519],
	]);
	assert.equal(afterGrow.scenes[0].shotDocument.frameCount, 520);

	// Split Wide at frame 59 -> untouched Close still updates camera; conflicting module start keeps user timing.
	const edSplit = createSession(base);
	const wideId = edSplit.scene().shotDocument.shots[0].id;
	edSplit.edit(row => ({ ...row, shotDocument: { ...row.shotDocument, shots: cutAtFrame(row.shotDocument.shots, wideId, 59, framing) } }));
	edSplit.store.rebase("project", sourceUpdate(defaults, movedCam.scenes[0]));
	assert.deepEqual(edSplit.scene().shotDocument.shots.map(s => [s.startFrame, s.endFrame]), [[0, 58], [59, 119], [120, 239]]);
	assert.deepEqual(edSplit.scene().shotDocument.shots[2].cameraKeys[0].framing, movedCam.scenes[0].shotDocument.shots[1].cameraKeys[0].framing);
	const conflict = scene("film", ["Runner"], 4, 240, [{ name: "Wide", start: 0 }, { name: "Close", start: 100 }]);
	const afterConflict = sourceUpdate(sourceDefaults(movedCam.scenes[0]), conflict.scenes[0])(edSplit.read());
	assert.deepEqual(afterConflict.scenes[0].shotDocument.shots.map(s => [s.startFrame, s.endFrame]), [[0, 58], [59, 119], [120, 239]]);
}

// authored-scenes-2: editing a cut's camera still allows new module cuts and length, while preserving user's edited camera and object move.
{
	const base = scene("film", ["Runner", "Watcher"], 0, 240, [{ name: "Wide", start: 0 }, { name: "Close", start: 120 }]);
	const defaults = JSON.parse(JSON.stringify(sourceDefaults(base.scenes[0])));
	const ed = createSession(base);
	ed.edit(row => {
		const shotDocument = structuredClone(row.shotDocument);
		shotDocument.shots[0].camera.cameraRail = null;
		const objects = row.objects.map(o => o.name === "Runner" ? { ...o, x: -0.8 } : o);
		return { ...row, objects, shotDocument };
	});
	const withThird = scene("film", ["Runner", "Watcher"], 2, 240, [{ name: "Wide", start: 0 }, { name: "Close", start: 120 }, { name: "Third", start: 200 }]);
	const afterThird = sourceUpdate(defaults, withThird.scenes[0])(ed.read());
	assert.deepEqual(afterThird.scenes[0].shotDocument.shots.map(s => [s.name, s.startFrame, s.endFrame]), [
		["Wide", 0, 119], ["Close", 120, 199], ["Third", 200, 239],
	]);
	assert.equal(afterThird.scenes[0].shotDocument.shots[0].camera.cameraRail, null, "hand-edited Wide camera kept");
	assert.equal(afterThird.scenes[0].objects.find(o => o.name === "Runner").x, -0.8, "hand-moved Runner kept");
	assert.equal(afterThird.scenes[0].objects.find(o => o.name === "Watcher").x, 2, "untouched Watcher follows module");

	const longer = scene("film", ["Runner", "Watcher"], 2, 480, [{ name: "Wide", start: 0 }, { name: "Close", start: 120 }]);
	const afterLonger = sourceUpdate(defaults, longer.scenes[0])(ed.read());
	assert.equal(afterLonger.scenes[0].shotDocument.frameCount, 480);
	assert.equal(afterLonger.scenes[0].shotDocument.shots[0].camera.cameraRail, null);
	assert.equal(afterLonger.scenes[0].shotDocument.shots[1].endFrame, 479);

	// Manual timeline length edit still protects user's explicit frameCount.
	const manualLen = structuredClone(base);
	manualLen.scenes[0].shotDocument.frameCount = 300;
	const afterManualLen = sourceUpdate(defaults, longer.scenes[0])(manualLen);
	assert.equal(afterManualLen.scenes[0].shotDocument.frameCount, 300);
}
console.log("PASS scene refresh across authored cuts and objects, stable hand edits, saved state, undo and redo");
