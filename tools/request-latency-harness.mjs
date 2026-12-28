#!/usr/bin/env node
import { performance } from "node:perf_hooks";
import * as THREE from "three";
import { sourceDigest } from "../src/project-source.js";
import { createSource } from "../src/scene-node/source.js";
import { loadSceneSource } from "../src/scene-node/source-loader.js";

const REQUEST = Object.freeze({
	text: "Place a chair left of the character, then frame the shot.",
	frames: 48,
	width: 96,
	height: 54,
});

// The body is intentionally fixed. A replay makes local layer comparisons
// reproducible without claiming to measure a provider's model latency.
const SCENE_CODE = `
export default function requestScene({ THREE: T, scene, group, mesh, material }) {
  const chair = group({ id: "chair", name: "Chair" }, scene, -1.4, 0.5, -2.4);
  mesh(chair, new T.BoxGeometry(1, 1, 1), material(0x96735c));
  const seat = group({ id: "seat", name: "Seat" }, chair, 0, 0.55, 0);
  mesh(seat, new T.BoxGeometry(1.25, 0.1, 1.25), material(0xb79273));
  const camera = new T.PerspectiveCamera(38, 16 / 9, 0.1, 100);
  camera.position.set(0, 1.8, 6);
  camera.lookAt(-0.3, 0.5, -1.5);
  return { scene, camera, frames: ${REQUEST.frames}, title: "Request replay" };
}
// Stable filler keeps module parsing representative of a small authored scene.
${"// authored scene bytes\n".repeat(500)}
`;
const SCENE_REVISION = await sourceDigest(SCENE_CODE);

const now = () => performance.now();
const sleep = milliseconds => new Promise(resolve => setTimeout(resolve, milliseconds));

function stage(name, work) {
	const started = now();
	const value = work();
	return Promise.resolve(value).then(result => ({ result, ms: now() - started, name }));
}

function directTools() {
	const scene = new THREE.Scene();
	const group = (name = "", parent = scene, x = 0, y = 0, z = 0) => {
		const object = new THREE.Group();
		object.name = typeof name === "object" ? name.name ?? name.id : name;
		object.position.set(x, y, z);
		parent.add(object);
		return object;
	};
	const mesh = (parent, geometry, material, x = 0, y = 0, z = 0) => {
		const object = new THREE.Mesh(geometry, material);
		object.position.set(x, y, z);
		parent.add(object);
		return object;
	};
	return { scene, group, mesh, material: color => new THREE.MeshBasicMaterial({ color }) };
}

async function importCode(code, tag) {
	const source = Buffer.from(code).toString("base64");
	return (await import("data:text/javascript;base64," + source + "#" + tag)).default;
}

function responseFor(code, counters, delayMs = 0) {
	return async () => {
		counters.requests++;
		counters.bytes += Buffer.byteLength(code);
		if (delayMs) await sleep(delayMs);
		return { ok: true, status: 200, arrayBuffer: async () => Buffer.from(code) };
	};
}

async function legacySceneSource(url, revision, counters, tag, networkMs) {
	const fetchImpl = responseFor(SCENE_CODE, counters, networkMs);
	const [first, second] = await Promise.all([fetchImpl(url), fetchImpl(url)]);
	const code = new TextDecoder().decode(await first.arrayBuffer());
	const importedCode = new TextDecoder().decode(await second.arrayBuffer());
	if (revision && await sourceDigest(code) !== revision) throw new Error("Scene changed during load.");
	const factory = await importCode(importedCode, tag + "-legacy");
	return { code, factory };
}

function pixelsFor(scene, camera, width, height) {
	const pixels = new Uint8Array(width * height * 4);
	const projected = new THREE.Vector3();
	scene.updateMatrixWorld(true);
	camera.updateMatrixWorld(true);
	scene.traverse(node => {
		if (!node.isMesh) return;
		projected.setFromMatrixPosition(node.matrixWorld).project(camera);
		if (projected.z < -1 || projected.z > 1) return;
		const x = Math.round((projected.x + 1) * (width - 1) / 2);
		const y = Math.round((1 - projected.y) * (height - 1) / 2);
		const color = node.material?.color;
		for (let dy = -1; dy <= 1; dy++) for (let dx = -1; dx <= 1; dx++) {
			const px = x + dx, py = y + dy;
			if (px < 0 || py < 0 || px >= width || py >= height) continue;
			const index = (py * width + px) * 4;
			pixels[index] = Math.round((color?.r ?? 0.5) * 255);
			pixels[index + 1] = Math.round((color?.g ?? 0.5) * 255);
			pixels[index + 2] = Math.round((color?.b ?? 0.5) * 255);
			pixels[index + 3] = 255;
		}
	});
	return pixels;
}

function mountedScene(source, document = source.createDocument()) {
	const scene = new THREE.Scene();
	const rows = document.scenes[0].objects;
	for (const row of rows) {
		const binding = source.instances.bindingFor(row);
		if (!binding) continue;
		const holder = new THREE.Group();
		holder.position.set(row.x, row.y, row.z);
		scene.add(holder);
		const entry = source.instances.instance(binding, row.id);
		entry.mount(holder);
		holder.add(entry.content);
	}
	return scene;
}

function digestPixels(pixels) {
	let hash = 2166136261;
	for (const byte of pixels) hash = Math.imul(hash ^ byte, 16777619) >>> 0;
	return hash.toString(16).padStart(8, "0");
}

async function runPipeline(kind, mode, tag, networkMs) {
	const counters = { requests: 0, bytes: 0 };
	const times = {};
	const model = await stage("model", () => ({ request: REQUEST.text, source: SCENE_CODE }));
	times.model = model.ms;
	const tool = await stage("tool", () => JSON.parse(JSON.stringify({ action: "scene_write", source: model.result.source })));
	times.tool = tool.ms;
	let scene, camera, source;
	const engine = await stage("engine", async () => {
		let factory;
		if (kind === "three") factory = await importCode(tool.result.source, tag + "-three");
		else if (mode === "legacy") ({ factory } = await legacySceneSource("/scene/content.js", SCENE_REVISION, counters, tag, networkMs));
		else ({ factory } = await loadSceneSource("/scene/content.js", SCENE_REVISION, {
			fetchImpl: responseFor(SCENE_CODE, counters, networkMs),
			importSource: (code, revision) => importCode(code, tag + "-cozy-" + (revision ?? "fresh")),
		}));
		if (kind === "cozy" && mode === "legacy") {
			// Before the static-camera guard, every long bare-camera shot took the
			// seven interior samples below. Keep that old behavior in the baseline.
			const previous = factory;
			factory = args => ({ ...previous(args), frame: () => {} });
		}
		if (kind === "three") {
			const tools = directTools();
			const built = factory({ THREE, ...tools });
			scene = built.scene;
			camera = built.camera;
		} else {
			source = createSource(factory, "en");
		const document = source.createDocument();
			source.seek(0);
		// The editor mounts authored roots under document pivots. Recreate that
		// small mount here so quality compares the same visible scene.
		scene = mountedScene(source, document);
			camera = source.camera;
		}
		return true;
	});
	times.engine = engine.ms;
	const render = await stage("render", () => pixelsFor(scene, camera, REQUEST.width, REQUEST.height));
	times.render = render.ms;
	const pixels = render.result;
	source?.dispose();
	return { kind, mode, times, totalMs: Object.values(times).reduce((sum, value) => sum + value, 0), requests: counters.requests, bytes: counters.bytes, pixels: digestPixels(pixels), pixelData: pixels };
}

function percentile(values, p = 0.5) {
	const sorted = [...values].sort((a, b) => a - b);
	return sorted[Math.min(sorted.length - 1, Math.floor((sorted.length - 1) * p))] ?? 0;
}

function summarize(rows) {
	const by = (kind, mode) => rows.filter(row => row.kind === kind && row.mode === mode);
	const median = (group, key) => percentile(group.map(row => row.times[key]));
	const baseline = by("cozy", "legacy"), optimized = by("cozy", "optimized");
	const kernelBefore = median(baseline, "engine"), kernelAfter = median(optimized, "engine");
	const wholeBefore = percentile(baseline.map(row => row.totalMs)), wholeAfter = percentile(optimized.map(row => row.totalMs));
	const reduction = (before, after) => ({ beforeMs: before, afterMs: after, savedMs: before - after, percent: before ? (before - after) / before * 100 : 0 });
	return {
		mediansMs: Object.fromEntries(["three", "cozy"].flatMap(kind => (kind === "cozy" ? ["legacy", "optimized"] : ["optimized"]).map(mode => [kind + "." + mode, Object.fromEntries(["model", "tool", "engine", "render"].map(key => [key, median(by(kind, mode), key)]))]))),
		kernelGain: reduction(kernelBefore, kernelAfter),
		wholeRequestGain: reduction(wholeBefore, wholeAfter),
		quality: {
			pixelMismatches: rows.filter(row => row.kind === "cozy" && row.pixels !== rows.find(other => other.kind === "three")?.pixels).length,
			baselineOptimizedMatch: baseline.every(row => row.pixels === optimized[0]?.pixels),
		},
		unresolvedRuleChecks: [
			{ rule: "provider model latency", status: "UNVERIFIED", reason: "fixed source replay omits network model time" },
			{ rule: "browser GPU render latency", status: "UNVERIFIED", reason: "CPU projection kernel is a deterministic render proxy" },
		],
	};
}

export async function runHarness({ iterations = 5, networkMs = 0 } = {}) {
	if (!Number.isInteger(iterations) || iterations < 1 || iterations > 50) throw new RangeError("iterations must be 1..50");
	if (!Number.isFinite(networkMs) || networkMs < 0 || networkMs > 1000) throw new RangeError("networkMs must be 0..1000");
	const rows = [];
	for (let i = 0; i < iterations + 1; i++) {
		rows.push(await runPipeline("three", "optimized", "run-" + i, networkMs));
		rows.push(await runPipeline("cozy", "legacy", "run-" + i, networkMs));
		rows.push(await runPipeline("cozy", "optimized", "run-" + i, networkMs));
	}
	const measured = rows.slice(3);
	return { schema: 1, request: REQUEST, iterations, networkMs, rows: measured.map(({ pixelData, ...row }) => row), summary: summarize(measured) };
}

if (import.meta.url === `file://${process.argv[1]}`) {
	const index = process.argv.indexOf("--iterations");
	const iterations = index < 0 ? 5 : Number(process.argv[index + 1]);
	const networkIndex = process.argv.indexOf("--network-ms");
	const networkMs = networkIndex < 0 ? 0 : Number(process.argv[networkIndex + 1]);
	console.log(JSON.stringify(await runHarness({ iterations, networkMs }), null, 2));
}
