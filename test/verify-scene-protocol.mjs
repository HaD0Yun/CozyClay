#!/usr/bin/env node
import assert from "node:assert/strict";
import { compactControlSteps, compactSceneMessage, compactSceneQuery } from "../bin/scene/protocol.mjs";

const populated = { action: "object.update", args: { id: "cube", patch: { x: 2 } } };
const compact = compactControlSteps([
	{ action: "undo", args: {} },
	{ action: "redo" },
	populated,
	{ action: "view.setGridView", args: null },
]);
assert.deepEqual(compact, [
	{ action: "undo" },
	{ action: "redo" },
	populated,
	{ action: "view.setGridView" },
]);

const query = {
	id: "request-1", action: "status", revision: "a".repeat(64),
	frame: 12, frames: [0, 24], inspect: ["Cube"], steps: [{ action: "undo", args: {} }],
	shotId: "shot-1", height: 720, reference: "environment",
};
assert.deepEqual(compactSceneMessage(query), {
	id: "request-1", action: "status", revision: "a".repeat(64), frame: 12, frames: [0, 24], inspect: ["Cube"],
	steps: [{ action: "undo" }], shotId: "shot-1", height: 720, reference: "environment",
});
assert.deepEqual(compactSceneQuery({ scope: "scope-1", ...query }), {
	scope: "scope-1", id: "request-1", action: "status", revision: "a".repeat(64), frame: 12, frames: [0, 24], inspect: ["Cube"],
	steps: [{ action: "undo" }], shotId: "shot-1", height: 720, reference: "environment",
});

const steps = Array.from({ length: 32 }, (_, i) => ({ action: i % 2 ? "view.setGridView" : "undo", args: {} }));
const oldBytes = Buffer.byteLength(JSON.stringify({ id: "r", action: "control", revision: "a".repeat(64), steps }));
const newBytes = Buffer.byteLength(JSON.stringify(compactSceneMessage({ id: "r", action: "control", revision: "a".repeat(64), steps })));
assert.ok(newBytes < oldBytes, `${newBytes} < ${oldBytes}`);
assert.equal(newBytes, oldBytes - 320, "32 empty args remove 10 bytes per step");
console.log(`PASS scene protocol compacts action payloads (${oldBytes} -> ${newBytes} bytes)`);
