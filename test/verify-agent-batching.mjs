#!/usr/bin/env node
import assert from "node:assert/strict";
import { createDocumentStore } from "../src/document-store.js";
import { createSession } from "../src/scene-node/session.js";
import { control } from "../src/scene-node/agent-control.js";

function scene() {
	return {
		id: "source-main",
		objects: [{ id: "obj", x: 0, y: 0, z: 0, rot: 0, scaleX: 1, scaleY: 1, scaleZ: 1, name: "Box", color: "#ffffff" }],
		stage: { characters: [] }, shotDocument: { shots: [] },
	};
}

// A deferred transaction publishes once while retaining one history entry per step.
{
	const store = createDocumentStore({ owned: { project: { value: 0 } }, dev: false });
	let notifications = 0;
	store.subscribe(() => notifications++);
	const transaction = store.beginAction("project", { deferPublish: true });
	transaction.update("project", value => ({ value: value.value + 1 }));
	const first = transaction.mark();
	transaction.update("project", value => ({ value: value.value + 1 }));
	const second = transaction.mark();
	transaction.commit({ historySnapshots: [first, second] });
	assert.equal(notifications, 1, "batch publication is one store notification");
	assert.equal(store.read("project").value, 2);
	assert.deepEqual(store.depths(), { past: 2, future: 0 }, "each action remains undoable");
	store.undo();
	assert.equal(store.read("project").value, 1);
	store.undo();
	assert.equal(store.read("project").value, 0);
	store.redo();
	assert.equal(store.read("project").value, 1);
	store.redo();
	assert.equal(store.read("project").value, 2);
}

function makeEditor() {
	const initial = scene();
	const editor = createSession({ scenes: [initial], activeSceneId: initial.id });
	let notifications = 0;
	editor.store.subscribe(() => notifications++);
	const view = {
		source: { template: { scenes: [initial] }, instances: { bindingFor: () => null } },
		tlFrameCount: 240, selectedHierarchyId: "shot", guideMode: "off", partColoursChoice: "off",
		workspaceLayout: { insetCollapsed: false }, gridView: false, autoColor: false, lookThroughShot: false,
		preset: "orbit", fovDeg: 35,
	};
	editor.bind(view, {
		"object.update": ({ id, patch }) => editor.edit(row => ({ ...row, objects: row.objects.map(object => object.id === id ? { ...object, ...patch } : object) })),
		"view.setGridView": ({ enabled }) => { view.gridView = Boolean(enabled); },
	});
	return { editor, view, notifications: () => notifications };
}

// Five authored updates share one publication, while each receipt and Undo step survives.
{
	const { editor, notifications } = makeEditor();
	const result = await control(editor, [1, 2, 3, 4, 5].map(x => ({ action: "object.update", args: { id: "obj", patch: { x } } })), async () => {});
	assert.deepEqual(result.done.map(step => step.changed), [true, true, true, true, true]);
	assert.equal(notifications(), 1, "five adjacent scene actions render once");
	assert.equal(editor.store.depths().past, 5, "five adjacent scene actions keep five Undo entries");
	for (let x = 4; x >= 0; x--) {
		editor.undoScene();
		assert.equal(editor.scene().objects[0].x, x);
	}
}

// A failed step commits earlier steps and reports the failing index without a partial write.
{
	const { editor, notifications } = makeEditor();
	await assert.rejects(
		control(editor, [
			{ action: "object.update", args: { id: "obj", patch: { x: 1 } } },
			{ action: "object.update", args: { id: "missing", patch: { x: 2 } } },
		], async () => {}),
		/Step 2 \(object\.update\).*Unknown id "missing".*steps before it stand/,
	);
	assert.equal(editor.scene().objects[0].x, 1);
	assert.equal(notifications(), 1, "a failed batch publishes the committed prefix once");
	assert.deepEqual(editor.store.depths(), { past: 1, future: 0 });
}

// View-dependent actions stay at a batch boundary and still receive their settle pause.
{
	const { editor, view, notifications } = makeEditor();
	let pauses = 0;
	await control(editor, [
		{ action: "object.update", args: { id: "obj", patch: { x: 1 } } },
		{ action: "view.setGridView", args: { enabled: true } },
	], async () => { pauses++; });
	assert.equal(view.gridView, true);
	assert.equal(pauses, 24, "view action keeps its four settle pauses after the batch settle");
	assert.equal(notifications(), 1, "the authored prefix published before the view action");
}

console.log("PASS agent control batching publishes once, preserves per-step undo, commits prefixes on errors, and isolates view actions");
