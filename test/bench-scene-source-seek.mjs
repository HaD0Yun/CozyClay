#!/usr/bin/env node
import { performance } from "node:perf_hooks";

const sourceRoot = process.env.SOURCE_ROOT ?? new URL("..", import.meta.url).pathname.replace(/\/$/, "");
const { createSource } = await import(`${sourceRoot}/src/scene-node/source.js`);
const duplicateCount = Number(process.argv[2] ?? 5000);
const frameList = Array.from({ length: 240 }, (_, frame) => frame);

function makeStaticSource() {
	const source = createSource(({ THREE: T }) => {
		const scene = new T.Scene(), root = new T.Group();
		root.name = "static";
		root.add(new T.Mesh(new T.BoxGeometry(1, 1, 1)));
		scene.add(root);
		return { scene, frames: frameList.length };
	});
	const record = source.createDocument().scenes[0].objects[0];
	const binding = source.instances.bindingFor(record);
	let syncCalls = 0;
	const sync = source.instances.sync;
	source.instances.sync = () => { syncCalls++; sync(); };
	for (let index = 0; index < duplicateCount; index++) source.instances.instance(binding, `copy-${index}`).mount();
	source.syncCalls = () => syncCalls;
	return source;
}

function measure() {
	const source = makeStaticSource();
	for (const frame of frameList) source.seek(frame);
	const samples = [];
	for (let round = 0; round < 9; round++) {
		const started = performance.now();
		for (const frame of frameList) source.seek(frame);
		samples.push(performance.now() - started);
	}
	const syncCalls = source.syncCalls();
	source.dispose();
	const sorted = [...samples].sort((a, b) => a - b);
	return { duplicateCount, frames: frameList.length, syncCalls, samplesMs: samples, medianMs: sorted[4] };
}

console.log(JSON.stringify(measure()));
