#!/usr/bin/env node
import { performance } from "node:perf_hooks";
import { execFileSync } from "node:child_process";
import * as THREE from "three";
import { createSource } from "../src/scene-node/source.js";

const DEFAULTS = Object.freeze({ iterations: 12, warmup: 3, frames: 240, cases: [[32, 8], [128, 8], [32, 32], [128, 32]] });
const percentile = (values, p) => {
	const sorted = [...values].sort((a, b) => a - b);
	return sorted[Math.min(sorted.length - 1, Math.floor((sorted.length - 1) * p))] ?? 0;
};
const measure = (work, iterations, warmup) => {
	for (let i = 0; i < warmup; i++) work();
	const samples = [];
	for (let i = 0; i < iterations; i++) {
		global.gc?.();
		const started = performance.now();
		work();
		samples.push(performance.now() - started);
	}
	return { p50Ms: percentile(samples, .5), p95Ms: percentile(samples, .95), samples };
};
const commit = () => {
	try { return execFileSync("git", ["rev-parse", "HEAD"], { encoding: "utf8" }).trim(); }
	catch { return "unknown"; }
};

function rawScene(roots, children) {
	const scene = new THREE.Scene();
	const camera = new THREE.PerspectiveCamera(40, 16 / 9, .1, 400);
	const geometry = new THREE.BoxGeometry(1, 1, 1), material = new THREE.MeshBasicMaterial({ color: 0x778899 });
	for (let i = 0; i < roots; i++) {
		const root = new THREE.Group();
		root.name = "prop-" + i;
		root.userData.cozyId = root.name;
		root.position.set(i % 32, 0, Math.floor(i / 32));
		for (let j = 0; j < children; j++) {
			const mesh = new THREE.Mesh(geometry, material);
			mesh.position.set((j % 4) * .2, Math.floor(j / 4) * .2, 0);
			root.add(mesh);
		}
		scene.add(root);
	}
	camera.position.set(0, 3, 8);
	camera.lookAt(0, 0, 0);
	return { scene, camera };
}

function cozyFactory(roots, children) {
	return ({ THREE: T, scene, group, mesh, material }) => {
		const geometry = new T.BoxGeometry(1, 1, 1), surface = material(0x778899);
		for (let i = 0; i < roots; i++) {
			const root = group({ id: "prop-" + i, name: "prop-" + i }, scene, i % 32, 0, Math.floor(i / 32));
			for (let j = 0; j < children; j++) mesh(root, geometry, surface, (j % 4) * .2, Math.floor(j / 4) * .2, 0);
		}
		const camera = new T.PerspectiveCamera(40, 16 / 9, .1, 400);
		camera.position.set(0, 3, 8);
		camera.lookAt(0, 0, 0);
		return { scene, camera, frames: 240 };
	};
}

function mount(source, document) {
	const scene = new THREE.Scene();
	for (const row of document.scenes[0].objects) {
		const binding = source.instances.bindingFor(row);
		const holder = new THREE.Group();
		holder.matrixAutoUpdate = false;
		holder.position.set(row.x, row.y, row.z);
		scene.add(holder);
		const entry = source.instances.instance(binding, row.id);
		entry.mount(holder);
		holder.add(entry.content);
	}
	return scene;
}

function runBenchmark({ iterations = DEFAULTS.iterations, warmup = DEFAULTS.warmup, frames = DEFAULTS.frames, cases = DEFAULTS.cases } = {}) {
	const rows = cases.map(([roots, children]) => {
		const raw = rawScene(roots, children);
		const rawWork = () => {
			for (let frame = 0; frame < frames; frame++) {
				raw.scene.updateMatrixWorld(true);
				raw.camera.updateMatrixWorld(true);
			}
		};
		const source = createSource(cozyFactory(roots, children));
		const mounted = mount(source, source.createDocument());
		const cozyWork = () => {
			for (let frame = 0; frame < frames; frame++) {
				source.seek(frame);
				source.instances.syncWorld();
				mounted.updateMatrixWorld(true);
				source.camera.updateMatrixWorld(true);
			}
		};
		const baseline = measure(rawWork, iterations, warmup);
		const optimized = measure(cozyWork, iterations, warmup);
		source.dispose();
		return {
			roots,
			children,
			nodes: roots * (children + 1),
			baseline,
			optimized,
			gainPercent: (baseline.p50Ms - optimized.p50Ms) / baseline.p50Ms * 100,
		};
	});
	return {
		schema: "cozyclay.static-world-bench.v1",
		commit: commit(),
		settings: { iterations, warmup, frames, cases },
		rows,
	};
}

function numberArg(argv, name, fallback) {
	const index = argv.indexOf(name);
	return index < 0 ? fallback : Number(argv[index + 1]);
}

if (import.meta.url === `file://${process.argv[1]}`) {
	const report = runBenchmark({
		iterations: numberArg(process.argv, "--iterations", DEFAULTS.iterations),
		warmup: numberArg(process.argv, "--warmup", DEFAULTS.warmup),
		frames: numberArg(process.argv, "--frames", DEFAULTS.frames),
	});
	console.log(JSON.stringify(report, null, 2));
}
