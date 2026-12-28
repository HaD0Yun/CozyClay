#!/usr/bin/env node
import { actionTable, validateAgentStep } from "../src/scene-node/agent-actions.js";

const iterations = Number(process.env.BENCH_N ?? 200_000);
const samples = Number(process.env.BENCH_SAMPLES ?? 3);
const context = {
	frames: 240,
	objects: [{ id: "obj-1", parent: null }, { id: "obj-2", parent: "obj-1" }],
	characters: [{ id: "char-1" }],
	shots: [{ id: "shot-1", startFrame: 0, endFrame: 119, cameraKeys: [{ id: "key-1", frame: 0 }] }],
	moduleObjects: [{ id: "obj-1", name: "Cube" }],
};
const scenarios = [
	["undo", "undo", {}],
	["shot.setLens", "shot.setLens", { fovDeg: 35 }],
	["object.update", "object.update", { id: "obj-1", patch: { x: 1 } }],
	["character.addWaypoint", "character.addWaypoint", { characterId: "char-1", frame: 48, x: 2, z: 1 }],
];
let sink = 0;
const measure = fn => {
	for (let i = 0; i < 20_000; i++) sink += fn();
	const runs = [];
	for (let sample = 0; sample < samples; sample++) {
		const start = process.hrtime.bigint();
		for (let i = 0; i < iterations; i++) sink += fn();
		runs.push(Number(process.hrtime.bigint() - start) / iterations);
	}
	runs.sort((a, b) => a - b);
	return { medianNs: runs[Math.floor(runs.length / 2)], minNs: runs[0], maxNs: runs.at(-1) };
};
const table = actionTable();
const actionTableBench = measure(() => Object.keys(actionTable()).length);
const validations = Object.fromEntries(scenarios.map(([name, action, args]) => [name, measure(() => {
	validateAgentStep(action, args, context);
	return 1;
})]));
console.log(JSON.stringify({ iterations, samples, actionCount: Object.keys(table).length, sharedTable: table === actionTable(), actionTable: actionTableBench, validations, sink }));
