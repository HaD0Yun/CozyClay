#!/usr/bin/env node
import os from "node:os";
import { execFileSync } from "node:child_process";
import { performance } from "node:perf_hooks";
import { pathToFileURL } from "node:url";
import * as THREE from "three";
import pkg from "../package.json" with { type: "json" };
import { createSource } from "../src/scene-node/source.js";

export const REPRESENTATIVE_REQUESTS = Object.freeze([
	{ id: "place_props", prompt: "선택된 캐릭터 주변에 의자와 소품을 배치하고 구도를 잡아", steps: [{ kind: "place", count: 12 }, { kind: "seek", frame: 48 }, { kind: "inspect", frames: [0, 48, 96] }] },
	{ id: "animate_camera", prompt: "장면을 4초 동안 재생하면서 카메라를 따라가게 해", steps: [{ kind: "animate", start: 0, end: 96 }, { kind: "inspect", frames: [0, 24, 48, 72, 96] }] },
	{ id: "inspect_scene", prompt: "대표 프레임의 오브젝트 위치와 카메라 구도를 확인해", steps: [{ kind: "seek", frame: 12 }, { kind: "inspect", frames: [12, 60, 120, 180] }] },
]);

const DEFAULTS = Object.freeze({ iterations: 20, warmup: 5, objectCount: 32 });
const clampInt = (value, min, max) => Math.max(min, Math.min(max, Math.trunc(value)));
const memory = () => process.memoryUsage();
const quantile = (values, q) => {
	const sorted = [...values].sort((a, b) => a - b), at = (sorted.length - 1) * q, lo = Math.floor(at), hi = Math.ceil(at);
	return sorted[lo] + (sorted[hi] - sorted[lo]) * (at - lo);
};
const stats = samples => {
	const ms = samples.map(sample => sample.ms), heap = samples.map(sample => sample.heapUsedBytes), rss = samples.map(sample => sample.rssBytes);
	return { count: ms.length, p50Ms: quantile(ms, .5), p95Ms: quantile(ms, .95), meanMs: ms.reduce((a, b) => a + b, 0) / ms.length, minMs: Math.min(...ms), maxMs: Math.max(...ms), peakHeapUsedBytes: Math.max(...heap), peakRssBytes: Math.max(...rss), samples };
};
const round = value => Number(value.toFixed(3));

function rawScene(objectCount) {
	const scene = new THREE.Scene(), camera = new THREE.PerspectiveCamera(38, 16 / 9, .1, 400), geometry = new THREE.BoxGeometry(1, 1, 1), material = new THREE.MeshBasicMaterial({ color: 0x8ca8c8 });
	const roots = [];
	for (let i = 0; i < objectCount; i++) {
		const root = new THREE.Group();
		root.name = `prop-${i}`;
		root.userData.cozyId = root.name;
		root.add(new THREE.Mesh(geometry, material));
		root.position.set((i % 8) * .8 - 2.8, .5, Math.floor(i / 8) * .8 - 1.5);
		scene.add(root);
		roots.push(root);
	}
	camera.position.set(0, 4, 8);
	camera.lookAt(0, .5, 0);
	return { scene, camera, roots, frame: 0, checksum: 0 };
}

function frameState(state, frame) {
	state.frame = frame;
	for (let i = 0; i < state.roots.length; i++) {
		const root = state.roots[i], phase = frame * .035 + i * .17;
		root.position.y = .5 + Math.sin(phase) * .08;
		root.rotation.y = phase * .25;
	}
	state.camera.position.x = Math.sin(frame * .018) * 2.2;
	state.camera.position.z = 8 + Math.cos(frame * .018) * .8;
	state.camera.lookAt(0, .5, 0);
}

function applyStep(state, step, seek = frameState) {
	if (step.kind === "place") {
		for (let i = 0; i < Math.min(step.count, state.roots.length); i++) {
			const angle = i * Math.PI * 2 / Math.max(1, step.count);
			state.roots[i].position.set(Math.cos(angle) * 2, .5, Math.sin(angle) * 2);
		}
	} else if (step.kind === "seek") seek(state, step.frame);
	else if (step.kind === "animate") for (let frame = step.start; frame <= step.end; frame++) seek(state, frame);
	else if (step.kind === "inspect") for (const frame of step.frames) {
		seek(state, frame);
		state.scene.updateMatrixWorld(true);
		for (const root of state.roots) state.checksum += root.matrixWorld.elements[12] * .000001;
	}
	state.scene.updateMatrixWorld(true);
}

function makeEngine(objectCount) {
	let state;
	const factory = () => {
		state = rawScene(objectCount);
		return { scene: state.scene, camera: state.camera, frames: 240, title: "Latency bench", frame: frame => frameState(state, frame) };
	};
	const source = createSource(factory);
	source.createDocument();
	return { source, state };
}

function controlRequest(request, objectCount) {
	const state = rawScene(objectCount);
	for (const step of request.steps) applyStep(state, step);
	return state.checksum;
}
function engineRequest(request, objectCount) {
	const { source, state } = makeEngine(objectCount);
	const seek = (_, frame) => source.seek(frame);
	for (const step of request.steps) applyStep(state, step, seek);
	const checksum = state.checksum;
	source.dispose();
	return checksum;
}
function requestRequest(request, objectCount) {
	const envelope = JSON.stringify({ id: request.id, prompt: request.prompt, steps: request.steps });
	const parsed = JSON.parse(envelope);
	if (!parsed.id || !Array.isArray(parsed.steps)) throw new Error("invalid benchmark request envelope");
	for (const step of parsed.steps) {
		if (!step || typeof step.kind !== "string") throw new Error("invalid benchmark step");
		if (step.kind === "inspect" && !Array.isArray(step.frames)) throw new Error("inspect needs frames");
	}
	return engineRequest(parsed, objectCount);
}

function timed(fn) {
	const before = memory(), started = performance.now();
	const checksum = fn();
	const elapsed = performance.now() - started, after = memory();
	return { ms: elapsed, heapUsedBytes: after.heapUsed, rssBytes: after.rss, heapDeltaBytes: after.heapUsed - before.heapUsed, checksum };
}
function measure(fn, iterations, warmup) {
	for (let i = 0; i < warmup; i++) fn();
	return stats(Array.from({ length: iterations }, () => { global.gc?.(); return timed(fn); }));
}

function gitCommit() {
	try { return execFileSync("git", ["rev-parse", "HEAD"], { encoding: "utf8" }).trim(); }
	catch { return "unknown"; }
}

export function runBenchmark({ iterations = DEFAULTS.iterations, warmup = DEFAULTS.warmup, objectCount = DEFAULTS.objectCount, requests = REPRESENTATIVE_REQUESTS, modelMs = null } = {}) {
	iterations = clampInt(iterations, 1, 1000);
	warmup = clampInt(warmup, 0, 1000);
	objectCount = clampInt(objectCount, 1, 1000);
	const rows = requests.map(request => {
		const control = measure(() => controlRequest(request, objectCount), iterations, warmup);
		const engine = measure(() => engineRequest(request, objectCount), iterations, warmup);
		const parsed = measure(() => requestRequest(request, objectCount), iterations, warmup);
		return {
			id: request.id,
			prompt: request.prompt,
			control,
			engine,
			request: parsed,
			separation: {
				engineOverheadP50Ms: round(engine.p50Ms - control.p50Ms),
				toolOverheadP50Ms: round(parsed.p50Ms - engine.p50Ms),
				engineShareOfRequestP50: round(engine.p50Ms / Math.max(parsed.p50Ms, .000001)),
				modelMs: modelMs == null ? null : Number(modelMs),
			},
		};
	});
	return {
		schema: "cozyclay.latency-bench.v1",
		createdAt: new Date().toISOString(),
		commit: gitCommit(),
		versions: { cozyclay: pkg.version, three: THREE.REVISION, node: process.version, platform: process.platform, arch: process.arch },
		settings: { iterations, warmup, objectCount, requestIds: requests.map(request => request.id), gc: typeof global.gc === "function" },
		host: { cpuCount: os.cpus().length, cpuModel: os.cpus()[0]?.model ?? "unknown", totalMemoryBytes: os.totalmem() },
		rows,
	};
}

export function markdownReport(report) {
	const lines = ["# Latency benchmark", "", `Commit ${report.commit} · CozyClay ${report.versions.cozyclay} · Three.js r${report.versions.three} · Node ${report.versions.node}`, "", `Settings iterations=${report.settings.iterations}, warmup=${report.settings.warmup}, objects=${report.settings.objectCount}`, "", "| Request | Control p50/p95 | Engine p50/p95 | Request p50/p95 | Engine overhead | Tool overhead | Peak heap |", "| --- | ---: | ---: | ---: | ---: | ---: | ---: |"];
	for (const row of report.rows) lines.push(`| ${row.id} | ${round(row.control.p50Ms)}/${round(row.control.p95Ms)} ms | ${round(row.engine.p50Ms)}/${round(row.engine.p95Ms)} ms | ${round(row.request.p50Ms)}/${round(row.request.p95Ms)} ms | ${row.separation.engineOverheadP50Ms} ms | ${row.separation.toolOverheadP50Ms} ms | ${Math.round(row.request.peakHeapUsedBytes / 1024)} KiB |`);
	lines.push("", "Control is the direct Three.js workload. Engine adds CozyClay source lifecycle and seek. Request adds JSON envelope parsing and validation. Model time is an optional input and is kept separate from local timings.");
	return lines.join("\n") + "\n";
}

function args(argv) {
	const out = { ...DEFAULTS, requests: REPRESENTATIVE_REQUESTS };
	for (let i = 0; i < argv.length; i++) {
		const arg = argv[i], value = argv[i + 1];
		if (arg === "--iterations") out.iterations = Number(value), i++;
		else if (arg === "--warmup") out.warmup = Number(value), i++;
		else if (arg === "--objects") out.objectCount = Number(value), i++;
		else if (arg === "--model-ms") out.modelMs = Number(value), i++;
		else if (arg === "--request") out.requests = REPRESENTATIVE_REQUESTS.filter(request => value.split(",").includes(request.id)), i++;
		else if (arg === "--out") out.out = value, i++;
		else if (arg === "--markdown") out.markdown = value, i++;
		else if (arg === "--help") out.help = true;
	}
	return out;
}

if (import.meta.url === pathToFileURL(process.argv[1]).href) {
	const options = args(process.argv.slice(2));
	if (options.help) console.log("Usage: node tools/benchmark-latency.mjs [--iterations N] [--warmup N] [--objects N] [--request id,id] [--model-ms N] [--out file] [--markdown file]");
	else {
		const report = runBenchmark(options);
		const json = JSON.stringify(report, null, 2) + "\n";
		if (options.out) await import("node:fs/promises").then(fs => fs.writeFile(options.out, json));
		if (options.markdown) await import("node:fs/promises").then(fs => fs.writeFile(options.markdown, markdownReport(report)));
		console.log(markdownReport(report));
	}
}
