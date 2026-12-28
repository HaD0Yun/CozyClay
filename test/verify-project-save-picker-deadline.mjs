import assert from "node:assert/strict";
import { saveProject, decodeProject } from "../src/scene-node/project-files.js";
import { createSession } from "../src/scene-node/session.js";
import { createSceneDocument } from "../src/scenes.js";

const editor = createSession(createSceneDocument());
editor.scenes.renameSceneDocumentFromUi(editor.read().activeSceneId, "Original");
const project = { name: "Draft" };
const before = editor.read();
const selected = Promise.withResolvers();
const written = [];
let closed = false;
const target = {
	name: "Chosen.cclayproject",
	createWritable: async () => ({ write: text => written.push(text), close() { closed = true; } }),
};
const windowBefore = globalThis.window;
const timer = globalThis.setTimeout;
const timeouts = [];
try {
	globalThis.window = { showOpenFilePicker() {}, showSaveFilePicker: () => selected.promise };
	globalThis.setTimeout = (fn, ms, ...args) => ms >= 30_000 ? timeouts.push(() => fn(...args)) : timer(fn, ms, ...args);
	const saving = saveProject(project, before, {}, null, () => {});
	editor.scenes.renameSceneDocumentFromUi(before.activeSceneId, "Edited");
	for (const fire of timeouts.splice(0)) fire();
	selected.resolve(target);
	assert.deepEqual(await saving, { target, name: "Chosen" });
	assert.ok(closed);
	assert.equal(written.length, 1);
	const saved = decodeProject({ file: { text: written[0] }, handle: target });
	assert.equal(saved.document.scenes[0].name, "Original");
	assert.equal(saved.handle, target);
	assert.equal(editor.scene().name, "Edited");
	assert.notEqual(before, editor.read(), "later edits remain dirty");
	globalThis.window.showSaveFilePicker = () => { throw new DOMException("cancel", "AbortError"); };
	await assert.rejects(saveProject(project, editor.read(), {}, null, () => {}), { name: "AbortError" });
	assert.equal(written.length, 1);
	await saveProject(project, editor.read(), {}, saved.handle, () => {});
	assert.equal(written.length, 2, "an existing handle saves without prompting");
	assert.equal(decodeProject({ file: { text: written[1] } }).document.scenes[0].name, "Edited");
	console.log("PASS pending save, edits in flight, picker cancellation and retry");
} finally {
	globalThis.window = windowBefore;
	globalThis.setTimeout = timer;
}
