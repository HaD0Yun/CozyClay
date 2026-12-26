import assert from "node:assert/strict";
import { createSceneDocument, LEGACY_SCENE_STORAGE_KEY, SCENES_STORAGE_KEY, SCENES_VERSION, serializeSceneDocument } from "../src/scenes.js";
import { loadProjectSession, storeProjectSession } from "../src/project.js";
import { openSource, rememberSource } from "../src/scene-node/source-session.js";
import { readPaneView } from "../src/scene-node/pane-view.js";
import { createSource } from "../src/scene-node/source.js";
import editorScene from "./fixtures/editor-scene.mjs";
import { setPlaybackFrame } from "../src/motion/playback-frame-store.js";
import { createSession } from "../src/scene-node/session.js";
import { shotActions, timelineOf } from "../src/scene-node/edit-shots.js";
import { sourceDefaults, sourceUpdate } from "../src/scene-node/source-update.js";
import { sourceLabels } from "../src/scene-node/source-labels.js";

const editor = createSession(createSceneDocument());
const { scene, scenes, perform, undoScene, redoScene, store } = editor;
const first = scene().id;
scenes.renameSceneDocumentFromUi(first, "Stage");
scenes.duplicateSceneDocumentFromUi(first);
const other = scene().id;
assert.notEqual(first, other);
scenes.selectSceneDocument(first);
assert.equal(scene().name, "Stage");
scenes.deleteSceneDocumentFromUi(other);
assert.equal(editor.read().scenes.length, 1);
undoScene();
assert.equal(editor.read().scenes.length, 2);
redoScene();
assert.equal(editor.read().scenes.length, 1);

let fovDeg = 40;
const captureCurrentFraming = () => ({ pos: { x: 3, y: 1, z: 4 }, yaw: 0, pitch: 0, fovDeg });
editor.bind({}, {
	...shotActions(editor, { captureCurrentFraming, setTlFrame: setPlaybackFrame }),
	"stage.write": patch => editor.stage(() => patch),
});
const run = (id, args) => {
	const result = perform(id, args);
	assert.ok(result.ok, id + " " + result.message);
	return result;
};
const shots = () => timelineOf(scene()).shots;
const shotId = run("shot.create").affectedIds[0];
const end = shots()[0].endFrame;
setPlaybackFrame(12);
run("shot.split", { shotId });
assert.deepEqual(shots().map(s => [s.startFrame, s.endFrame]), [[0, 11], [12, end]]);
const keys = () => shots()[0].cameraKeys;
run("shot.addKey", { shotId, frame: 4 });
const keyId = keys()[1].id;
fovDeg = 52;
run("shot.addKey", { shotId, frame: 4 });
assert.equal(keys().length, 2);
assert.equal(keys()[1].id, keyId);
assert.equal(keys()[1].framing.fovDeg, 52);
run("shot.moveKey", { shotId, keyId, frame: 60 });
assert.equal(keys()[1].frame, 11);
run("shot.removeKey", { shotId, keyId });
assert.equal(keys().length, 1);
undoScene();
assert.equal(keys()[1].frame, 11);

// A hand framing is stored on every key of a shot that stands still, and between the keys of a move it is left to the user to key.
const keysOf = () => shots()[1].cameraKeys, second = shots()[1].id;
fovDeg = 33;
setPlaybackFrame(20);
run("shot.setFraming", { shotId: second });
assert.deepEqual(keysOf().map(key => [key.frame, key.framing.fovDeg]), [[12, 33]]);
run("shot.addKey", { shotId: second, frame: 30 });
fovDeg = 36;
run("shot.setFraming", { shotId: second });
assert.deepEqual(keysOf().map(key => [key.frame, key.framing.fovDeg]), [[12, 36], [30, 36]], "a still shot does not start to drift");
fovDeg = 33;
run("shot.addKey", { shotId: second, frame: 30 });
fovDeg = 44;
run("shot.setFraming", { shotId: second });
assert.deepEqual(keysOf().map(key => key.framing.fovDeg), [36, 33]);
setPlaybackFrame(30);
run("shot.setFraming", { shotId: second });
assert.deepEqual(keysOf().map(key => key.framing.fovDeg), [36, 44]);

// A shorter timeline trims the shot it cuts through and removes the ones past its end, as one undo step.
const layout = () => shots().map(s => [s.startFrame, s.endFrame]), before = layout();
run("shot.setTimeline", { frameCount: 24 });
assert.deepEqual(layout(), [[0, 11], [12, 23]]);
run("shot.setTimeline", { frameCount: 12 });
assert.deepEqual(layout(), [[0, 11]]);
undoScene();
undoScene();
assert.deepEqual(layout(), before);

// A drag produces a single history entry. Neither a late pointer nor a
// queued source revision may overwrite a new gesture.
const start = () => run("run.begin", { id: "stage.write" }).txId;
const update = (txId, shotAspect) => run("run.update", { txId, args: { shotAspect } });
const old = scene().stage.shotAspect;
const txId = start();
update(txId, "4:3");
update(txId, "1:1");
assert.equal(scene().stage.shotAspect, "1:1");
assert.throws(() => store.rebase("project", doc => doc), { code: "TARGET_BUSY" });
run("run.commit", { txId });
assert.equal(perform("run.cancel", { txId }).ok, false);
undoScene();
assert.equal(scene().stage.shotAspect, old);
redoScene();
const next = start();
assert.equal(perform("run.update", { txId, args: { shotAspect: "9:16" } }).ok, false);
update(next, "9:16");
run("run.cancel", { txId: next });
assert.equal(scene().stage.shotAspect, "1:1");
editor.startPointer();
editor.beginPointer();
editor.stage(() => ({ shotAspect: "9:16" }));
editor.finishPointer(true);
assert.equal(editor.editing, false);
assert.equal(scene().stage.shotAspect, "1:1");

const previous = scene();
run("shot.rename", { shotId, name: "Hand cut" });
const generated = { ...previous, name: "Updated stage", objects: [{ id: "root", name: "Cart", x: 1, y: 2, z: 3 }] };
store.rebase("project", sourceUpdate(sourceDefaults(previous), generated));
assert.equal(shots()[0].name, "Hand cut");
undoScene();
assert.equal(shots()[0].name, previous.shotDocument.shots[0].name);
assert.equal(scene().objects[0].name, "Cart");
assert.equal(scene().name, "Updated stage");
redoScene();
assert.equal(shots()[0].name, "Hand cut");
assert.equal(scene().objects.length, 1);

// Convert only names originally supplied as translations. Leave user text,
// unrelated scenes and copy suffixes intact.
const { label, restore } = sourceLabels("en");
const session = { name: "개인 작업" };
const source = { sceneId: "main", title: label("Stage", "무대", "舞台"),
	instances: { bindingFor: row => row.bound ? { record: { name: label("Cart", "수레", "车") } } : null },
	cuts: new Map([[0, label("Intro", "도입", "开场")], [12, label("Pan", "이동", "摇摄")]]) };
const main = { id: "main", name: "무대", objects: [{ name: "수레 2", bound: true, sourceRoot: "a" }, { name: "수레" }],
	shotDocument: { shots: [{ startFrame: 0, name: "开场" }, { startFrame: 12, name: "직접 지정" }] } };
const copy = { ...structuredClone(main), id: "copy" };
restore({ scenes: [main, copy] }, session, source);
assert.equal(session.name, "개인 작업");
assert.equal(main.name, "Stage");
assert.equal(copy.name, "무대");
assert.deepEqual(main.objects.map(v => v.name), ["Cart 2", "수레"]);
assert.deepEqual(main.shotDocument.shots.map(v => v.name), ["Intro", "직접 지정"]);
console.log("PASS scene actions, camera edits, stale gestures, live rebase, locale restoration");

// A source-backed scene must not replace a previous Studio document at this origin.
const originalStorage = Object.getOwnPropertyDescriptor(globalThis, "localStorage");
const originalWindow = Object.getOwnPropertyDescriptor(globalThis, "window");
const records = new Map();
const storage = {
	getItem: key => records.get(key) ?? null,
	setItem: (key, value) => records.set(key, value),
};
const preview = createSource(editorScene);
preview.template = preview.createDocument();
preview.defaults = sourceDefaults(preview.template.scenes[0]);
preview.revision = "first";
function open(scope) {
	preview.startup = openSource(preview, scope);
	return preview.startup.document.scenes[0];
}
function move(scope, x) {
	open(scope);
	const doc = structuredClone(preview.startup.document);
	doc.scenes[0].objects[0].x = x;
	rememberSource(preview, doc);
}
try {
	Object.defineProperty(globalThis, "localStorage", { configurable: true, value: storage });
	for (const [key, raw] of [
		[SCENES_STORAGE_KEY, serializeSceneDocument(createSceneDocument())],
		[LEGACY_SCENE_STORAGE_KEY, JSON.stringify({ version: 1, objects: [] })],
	]) {
		records.clear();
		storage.setItem(key, raw);
		storeProjectSession("Older studio", {}, storage);
		assert.equal(open("").id, preview.sceneId);
		move("", 11);
		assert.equal(open("").objects[0].x, 11);
		assert.equal(loadProjectSession(storage).name, "Older studio");
		assert.equal(storage.getItem(key), raw);
		if (key !== SCENES_STORAGE_KEY) assert.equal(storage.getItem(SCENES_STORAGE_KEY), null);
	}
	records.clear();
	move("", 1);
	move("first-file", 2);
	move("second-file", 3);
	assert.equal(open("").objects[0].x, 1);
	assert.equal(open("first-file").objects[0].x, 2);
	assert.equal(open("second-file").objects[0].x, 3);

	const newer = JSON.stringify({ version: SCENES_VERSION + 1 });
	preview.startup.storage.setItem(SCENES_STORAGE_KEY, newer);
	const beforeOpen = new Map(records);
	assert.equal(open("second-file").id, preview.sceneId);
	assert.equal(preview.startup.saveBlocked, true);
	rememberSource(preview, preview.template);
	assert.deepEqual(records, beforeOpen);

	records.clear();
	const projectFiles = { pickForOpen() {}, pickForSave() {}, read() {}, write() {} };
	Object.defineProperty(globalThis, "window", { configurable: true, value: { cozyclayHost: { projectFiles } } });
	assert.equal(open("").id, preview.sceneId, "an explicit --file at the default path is still a source");
	records.clear();
	const firstPane = openSource(preview, "", true);
	const blank = firstPane.document.scenes[0];
	assert.notEqual(blank.id, preview.sceneId);
	assert.equal(openSource(preview, "", true).document.activeSceneId, blank.id);
	const point = { x: 1, y: 2, z: 3 };
	const view = { sceneId: blank.id, position: point, target: { ...point, z: 0 }, lookThroughShot: true, frame: 1000 };
	const read = value => readPaneView({ getItem: () => JSON.stringify(value) }, blank);
	assert.deepEqual(read(view), { ...view, auto: false, frame: (blank.shotDocument?.frameCount || 240) - 1 });
	assert.equal(read({ ...view, auto: true }).auto, true, "a view the user never moved says so");
	assert.equal(read({ ...view, sceneId: preview.sceneId }), null);
	assert.equal(read({ ...view, position: { ...point, y: null } }), null);
	assert.equal(read({ ...view, frame: -1 }), null);
	assert.equal(readPaneView({ getItem: () => "{" }, blank), null);
	assert.equal(readPaneView({ getItem() { throw new Error("private"); } }, blank), null);

	Object.defineProperty(globalThis, "localStorage", { configurable: true, get() { throw new Error("denied"); } });
	assert.equal(open("").id, preview.sceneId);
	assert.equal(preview.startup.saveBlocked, true);
	rememberSource(preview, preview.template);
} finally {
	preview.dispose();
	if (originalWindow) Object.defineProperty(globalThis, "window", originalWindow);
	else delete globalThis.window;
	if (originalStorage) Object.defineProperty(globalThis, "localStorage", originalStorage);
	else delete globalThis.localStorage;
}
console.log("PASS per-file edits survive reload and preserve older, newer and inaccessible storage");
