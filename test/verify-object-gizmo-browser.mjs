// A manual transform sits above a root animated by the source module.
// Use the real grab point, input events, history and per-file autosave.
import assert from "node:assert/strict";
import { cameraBrowser, savedScene } from "./camera-browser-harness.mjs";

const b = await cameraBrowser();
const id = "three-ship";
const row = `[data-node-id="object:${id}"]`;
const ready = `window.__cozyclay?.editorCam && document.querySelector('${row} .hierarchy-row')`;
const object = `${savedScene}?.objects.find(o => o.id === '${id}')`;
const arrow = "(window.__gizmoHandles?.() ?? []).find(h => h.axis === 'x' && window.__gizmoPick?.(h.x,h.y) === 'x')";

try {
	await b.waitFor(ready);
	await b.click(row + " .hierarchy-row");
	const before = await b.sample(object);
	const { x, y } = await b.sample(arrow);
	await b.drag({ x, y }, 96, 0);
	const moved = await b.sample(object, `value && Math.abs(value.x - ${before.x}) > 0.01`);
	assert.deepEqual([moved.y, moved.z], [before.y, before.z], "a drag along X preserves Y and Z");
	await b.key("z", 2);
	await b.sample(object, `value?.x === ${before.x}`);
	await b.key("z", 10);
	await b.sample(object, `value?.x === ${moved.x}`);

	await b.navigate(b.base);
	await b.waitFor(ready);
	await b.click(row + " .hierarchy-row");
	const restored = await b.sample(arrow);
	assert.equal((await b.evaluate(object)).x, moved.x);
	assert.ok(restored.x > x + 35, "the restored gizmo follows the translated root");
	console.log("PASS source root drag, one-step undo, redo and reload with translated gizmo");
} finally { b.close(); }
