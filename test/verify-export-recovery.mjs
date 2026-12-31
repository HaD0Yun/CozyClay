#!/usr/bin/env node
// Execute the scene editor's production export functions at their renderer/encoder seams.
// Browser QA separately covers React rendering, real WebGL and WebCodecs.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { EventEmitter } from "node:events";
import * as THREE from "three";
import { exportFailureCode } from "../src/analytics.js";
import { startExportAttempt } from "../src/export-attempt.js";
import { keyframePackEntries, keyframePackName } from "../src/keyframe-pack.js";
import { buildZip } from "../src/zip-store.js";
import { DEPTH_SOFTEN_PX, PLATE_PASS, createDepthSoftener, depthRangeOverFrames, surveyedDepthPlate } from "../src/depth-plate.js";
import { withPoseFadeLifted } from "../src/pose-fade.js";
import { placeOf, snapshotExportRig, restoreExportRig } from "../src/shell/export-rig.js";
import { isProxyFigure } from "../src/scenes.js";
import { placementAt } from "../src/root-path.js";
import { applyCameraOptics } from "../src/camera-optics.js";
import { timelineSpan } from "../src/timeline-extent.js";
import { fovToFocalMm } from "../src/shot.js";
import { blurmoveRefSize, createBlurmoveDecorator } from "../src/blurmove-ref.js";
// Load the same hooks as the editor while supplying CPU-only renderer, encoder,
// React hooks and file handoff. Keep the real jobs, capture, ranges and retry.
const modules = ["shell/export-jobs", "shell/export-video", "shell/export-packs", "scene-node/use-capture", "scene-node/use-exports"];
const source = modules.map(file => readFileSync(new URL(`../src/${file}.js`, import.meta.url), "utf8")
	.replace(/^import .*;$/gm, "").replace(/^export function /gm, "function ")).join("\n");
const load = new Function("deps", `with (deps) { ${source}
	let last;
	function exportTools(inputs) {
		const jobs = createExportJobs(inputs);
		const video = createVideoExports({ ...inputs, ...jobs });
		const packs = createPackExports({ ...inputs, ...jobs, ...video, bufferToPng });
		last = { ...inputs, ...jobs, ...video, ...packs };
		return last;
	}
	function render() {
		resetHooks();
		const capture = useCapture(deps);
		capture.captureRef.current = deps.captureRef.current;
		return useExports({ ...deps, ...capture, activeShot: deps.shots[0] });
	}
	const first = useCapture(deps);
	return {
		exportShotVideo: (args = {}) => render().actions["export.shotVideo"]({ scope: "shot", ...args }),
		exportDepthVideo: (...args) => render().exportDepthVideo(...args),
		exportReferenceVideo: () => render().exportReferenceVideo(),
		exportKeyframePacks: (...args) => render().exportKeyframePacks(...args),
		stopShotRecording: () => render().stopShotRecording(), retryExport: () => render().retryExport(),
		withExportFrame: first.withExportFrame,
		get job() { return last?.recRef.current ?? null; }, get request() { return last?.retryExportRef.current; }
	};
}`);

function deferred() {
	let resolve, reject;
	const promise = new Promise((yes, no) => { resolve = yes; reject = no; });
	return { promise, resolve, reject };
}
function bounded(promise) {
	let timer;
	return Promise.race([promise, new Promise((_, reject) => {
		timer = setTimeout(() => reject(new Error("export seam signal timed out")), 5000);
	})]).finally(() => clearTimeout(timer));
}
function fixture() {
	const events = new EventEmitter();
	const statuses = [], lifecycle = [], legacy = [], downloads = [], encodes = [], captures = [], targets = [];
	let hookIndex = 0, refIndex = 0;
	const hooks = [], refs = [];
	const camera = new THREE.PerspectiveCamera(46, 2, 0.1, 100);
	camera.position.set(7, 8, 9);
	camera.rotation.order = "ZXY";
	camera.rotation.set(0.1, 0.2, 0.3);
	const rig = new THREE.Group();
	const parent = new THREE.Group();
	parent.position.set(2, 0, 3);
	parent.rotation.y = 0.5;
	// As PlaybackCharacter mounts it: the place, the clickable body at its origin, the rig.
	const body = new THREE.Group();
	parent.add(body);
	body.add(rig);
	rig.scale.setScalar(0.01);
	const bone = new THREE.Bone();
	bone.position.set(1, 2, 3);
	rig.add(bone);
	const framing = { pos: { x: 1, y: 2, z: 4 }, yaw: 0.4, pitch: -0.2, fovDeg: 35 };
	const shots = [0, 1].map((index) => ({ id: `shot-${index}`, name: `Shot ${index}`, startFrame: index * 2, endFrame: index * 2 + 1,
		cameraKeys: [{ id: `key-${index}`, frame: index * 2, framing: structuredClone(framing) }] }));
	const deps = {
		useEffect: () => {}, useMemo: fn => fn(), applyCameraOptics, poseAt() {},
		withPoseFadeLifted, placeOf, snapshotExportRig, restoreExportRig,
		resetHooks() { hookIndex = refIndex = 0; },
		useRef: value => refs[refIndex++] ??= { current: value },
		useState: (value) => {
			const index = hookIndex++;
			if (!(index in hooks)) hooks[index] = value;
			return [value, (next) => {
				hooks[index] = typeof next === "function" ? next(hooks[index]) : next;
				if (index === 1) { statuses.push(next); events.emit("status", next); }
			}];
		},
		shots, tlFrame: 0, tlFrameCount: 360, tlFps: 24, TIMELINE_FPS: 24,
		characters: [{ id: "cast", x: 2, y: 0, z: 3, rot: 30, scale: 1 }], characterViews: [], activeChar: { id: "cast" }, motion: null,
		playbackScene: { frameCount: 360 }, shotOutput: { width: 2, height: 2 },
		shotCamRef: { current: camera }, rigs: { cast: rig },
		look: { current: { yaw: 0.2, pitch: 0.1, roll: 0 } }, propFrameRef: { current: 42 }, propSyncRef: { current: () => {} }, syncCarriers() {}, syncPhysicsOverlays() {},
		captureRef: { current: { createExportCapture(output) {
			const target = { output: { ...output }, disposed: false, scene: {}, render() {
				const state = { camera: camera.position.toArray(), fov: camera.fov, scale: rig.scale.toArray(), placement: parent.position.toArray(), world: rig.getWorldPosition(new THREE.Vector3()).toArray(), bone: bone.position.toArray() };
				captures.push(state);
				if (deps.renderError) throw deps.renderError;
				return new Uint8Array(output.width * output.height * 4).fill(Math.round(camera.position.x + rig.scale.x * 100 + bone.position.x));
			}, dispose() { target.disposed = true; } };
			targets.push(target);
			return target;
		} } },
		isProxyFigure,
		sampleAt: (_scene, shot) => ({ camera: shot?.cameraKeys[0]?.framing }), placementAt,
		shotAtFrame: (list, frame) => list.find((shot) => frame >= shot.startFrame && frame <= shot.endFrame),
		shotIndexAtFrame: (list, frame) => list.findIndex((shot) => frame >= shot.startFrame && frame <= shot.endFrame),
		timelineContentExtent: () => 0, timelineSpan, promptClips: [], multiModelFootage: null,
		source: null, sceneObjects: [], ko: (english) => english, isKo: false, setToast() {}, setRecordedVideoName() {},
		startExportAttempt: (descriptor) => startExportAttempt(descriptor, { capture: (event, props) => lifecycle.push({ event, props }) }),
		exportFailureCode, track: (event) => legacy.push(event), trackFeature() {}, trackActivation() {},
		// #466: the optional use-case question after a finished export.
		moveSequence: { slate: "original-shot" },
		// The workspace helper (saveExport, src/export-workspace.js) owns the browser
		// handoff now; this seam records the same file names the old download anchor
		// did, and throws where an injected handoff fails.
		async saveExport(_source, name) {
			if (deps.downloadFailure?.(name)) throw new Error("injected handoff failure");
			downloads.push(name);
			return { method: "download", name };
		},
		bufferToPng: (buffer) => `data:image/png;base64,${Buffer.from(buffer).toString("base64")}`,
		keyLight: {}, shot: { focalMm: 35 }, fovDeg: 35, shotAspectKey: "16:9", fovToFocalMm,
		shotCaptureMeta: ({ shot, size }) => ({ title: shot.name, size }), buildShotPrompt: () => "fixture prompt",
		keyframePackEntries, keyframePackName, buildZip, blurmoveRefSize, createBlurmoveDecorator,
		renderPass: (capture) => capture.render(), depthRangeOverFrames, surveyedDepthPlate, PLATE_PASS, createDepthSoftener, DEPTH_SOFTEN_PX,
		async exportOffscreenVideo(options) {
			encodes.push(options);
			events.emit("encode", options);
			if (deps.encodeGate) await deps.encodeGate.promise;
			options.signal.throwIfAborted();
			if (deps.encodeError) throw deps.encodeError;
			options.onPhase?.({ phase: "encoding", cancellable: true });
			for (let frame = options.startFrame; frame <= options.endFrame; frame += 1) {
				// The real encoder marks exceptions thrown by capture as render failures.
				try { options.capture(frame, options.passKind); }
				catch (error) { throw Object.assign(error, { exportFailureCode: "render_failed" }); }
				options.onFrame?.({ index: frame - options.startFrame, frameCount: options.endFrame - options.startFrame + 1 });
			}
			options.onPhase?.({ phase: "finalizing", stage: "flush", cancellable: true });
			options.onPhase?.({ phase: "finalizing", stage: "mux", cancellable: false });
			return { blob: new Blob([new Uint8Array([1, 2])]), mimeType: "video/mp4", frameCount: options.endFrame - options.startFrame + 1 };
		},
	};
	const api = load(deps);
	const signal = (name, predicate = () => true) => {
		const ready = deferred();
		const listener = (value) => { if (predicate(value)) { events.off(name, listener); ready.resolve(value); } };
		events.on(name, listener);
		return bounded(ready.promise).finally(() => events.off(name, listener));
	};
	return { api, deps, camera, rig, parent, bone, statuses, lifecycle, legacy, downloads, encodes, captures, targets, signal,
		get status() { return hooks[1]; }, get busy() { return hooks[0]; } };
}
function terminals(run) { return run.lifecycle.filter(({ event }) => event !== "export:attempt_started"); }
function assertPaired(run, count) {
	const starts = run.lifecycle.filter(({ event }) => event === "export:attempt_started");
	assert.equal(starts.length, count);
	assert.equal(terminals(run).length, count);
	assert.equal(new Set(starts.map(({ props }) => props.attempt_id)).size, count);
	for (const start of starts) assert.equal(terminals(run).filter(({ props }) => props.attempt_id === start.props.attempt_id).length, 1);
}
function editor(run) {
	return { camera: run.camera.position.toArray(), quaternion: run.camera.quaternion.toArray(), order: run.camera.rotation.order,
		fov: run.camera.fov, scale: run.rig.scale.toArray(), placement: run.parent.position.toArray(), bone: run.bone.position.toArray(),
		look: { ...run.deps.look.current }, propFrame: run.deps.propFrameRef.current };
}

// A filmstrip borrows the export pose without opening a recording job.
// Its small capture must leave the editor intact even if the draw fails.
{
	const preview = fixture();
	const original = editor(preview);
	const target = preview.deps.captureRef.current.createExportCapture({ width: 192, height: 108 });
	try {
		const pixels = preview.api.withExportFrame(2, null, target);
		assert.equal(pixels.byteLength, 192 * 108 * 4);
		assert.deepEqual(preview.captures[0].camera, [1, 2, 4]);
		assert.deepEqual(preview.captures[0].world, [2, 0, 3], "a character is drawn where it stands, not at twice the distance");
		assert.deepEqual(editor(preview), original);
		preview.deps.renderError = new Error("preview interrupted");
		assert.throws(() => preview.api.withExportFrame(2, null, target), /preview interrupted/);
		assert.deepEqual(editor(preview), original);
		assert.equal(preview.api.job, null);
		assert.equal(preview.lifecycle.length, 0);
		assert.deepEqual(preview.deps.shots.map(shot => shot.startFrame), [0, 2]);
	} finally {
		target.dispose();
	}
}
console.log("PASS filmstrip draws restore camera, pose and time without recording");

// Guard is acquired before depth, pack endpoint captures, or even a frame's
// synchronous handoff. A second video click must never toggle cancellation.
for (const kind of ["video", "depth_video", "keyframe_pack"]) {
	const run = fixture();
	const first = kind === "video" ? run.api.exportShotVideo() : kind === "depth_video" ? run.api.exportDepthVideo()
		: run.api.exportKeyframePacks();
	const job = run.api.job;
	assert.ok(job, `${kind} acquires the shared ref synchronously`);
	await Promise.all([run.api.exportShotVideo(), run.api.exportDepthVideo(), run.api.exportReferenceVideo(), run.api.exportKeyframePacks(), run.api.retryExport(), run.api.retryExport()]);
	assert.equal(job.controller.signal.aborted, false, "duplicate clicks do not cancel");
	await bounded(first);
	assert.equal(run.status.phase, "completed");
	assert.equal(run.api.job, null);
	assert.ok(run.targets.every((target) => target.disposed));
	assertPaired(run, 1);
}
console.log("PASS video, depth and keyframe packs and duplicate retries share one synchronous lock and one lifecycle");

// A failure retains the request, but runtime resources and editor state are
// sampled afresh on retry. No state setter may restore old authored settings.
const retry = fixture();
const originalEditor = editor(retry);
retry.deps.encodeError = Object.assign(new Error("codec unavailable"), { exportFailureCode: "unsupported_codec" });
await retry.api.exportShotVideo();
assert.equal(retry.status.code, "unsupported_codec");
assert.deepEqual(editor(retry), originalEditor);
const request = retry.api.request;
// Each editor change installs a new immutable document.
retry.deps.shots = structuredClone(retry.deps.shots);
retry.deps.shots[0].startFrame = 100;
retry.deps.shots[0].endFrame = 200;
retry.deps.shots[0].cameraKeys[0].framing.pos.x = 99;
retry.deps.shotOutput = { width: 4, height: 4 };
retry.deps.tlFrame = 2;
retry.camera.position.set(20, 21, 22);
retry.camera.fov = 60;
retry.rig.scale.setScalar(0.012);
retry.parent.position.set(15, 0, 16);
retry.bone.position.set(9, 8, 7);
const edited = editor(retry);
retry.deps.encodeError = null;
const entered = retry.signal("encode");
retry.deps.encodeGate = deferred();
const retried = retry.api.retryExport();
const config = await entered;
assert.equal(retry.api.request, request);
assert.deepEqual([config.startFrame, config.endFrame, config.width, config.height], [0, 1, 2, 2]);
const duplicate = retry.api.retryExport();
assert.equal(duplicate, undefined);
retry.deps.encodeGate.resolve();
await bounded(retried);
assert.equal(retry.status.phase, "completed");
assert.deepEqual(retry.captures[0].camera, [1, 2, 4]);
assert.equal(retry.captures[0].fov, 35);
assert.deepEqual(retry.captures[0].placement, [2, 0, 3]);
assert.deepEqual(editor(retry), edited, "retry restores current editor, not the request snapshot");
assert.equal(retry.deps.shots[0].cameraKeys[0].framing.pos.x, 99);
assert.equal(retry.downloads.length, 1);
assertPaired(retry, 2);
assert.equal(retry.legacy.filter((event) => event === "export:video_succeeded").length, 1);
assert.ok(retry.statuses.some((status) => status.phase === "encoding" && status.completedFrames === 2 && status.frameCount === 2));
assert.ok(retry.statuses.some((status) => status.phase === "finalizing" && status.stage === "mux" && !status.cancellable && status.frameCount === undefined));
console.log("PASS retry preserves shot/camera/range/output and cast transforms without overwriting current edits");

const staticShot = fixture();
staticShot.deps.shots[0].cameraKeys = [];
const before = structuredClone(staticShot.deps.shots);
staticShot.deps.encodeError = Object.assign(new Error("encode"), { exportFailureCode: "encode_failed" });
await staticShot.api.exportShotVideo();
assert.deepEqual(staticShot.deps.shots, before);
staticShot.deps.encodeError = null;
await staticShot.api.retryExport();
assert.deepEqual(staticShot.deps.shots, before, "a retry never writes a camera key into the project");
assertPaired(staticShot, 2);

// A named output size renders and encodes at that size; odd sides round down
// to even (H.264 needs even sides).
const sized = fixture();
await sized.api.exportShotVideo({ output: { width: 737, height: 416 } });
assert.equal(sized.status.phase, "completed");
assert.deepEqual([sized.encodes[0].width, sized.encodes[0].height], [736, 416], "the encoder takes the requested size, rounded to even");
assert.deepEqual(sized.targets.map((target) => target.output), [{ width: 736, height: 416 }], "one capture target, made at the even size");
await sized.api.retryExport();
assert.deepEqual([sized.encodes[1].width, sized.encodes[1].height], [736, 416], "retry keeps the requested size");
const preset = fixture();
await preset.api.exportShotVideo();
assert.deepEqual([preset.encodes[0].width, preset.encodes[0].height], [2, 2], "without a size the shot aspect's preset decides");
console.log("PASS a video export renders at a requested output size, else at the shot preset");

// A camera-only scene must export the whole clock, including time outside cuts.
const sequence = fixture();
sequence.deps.tlFrame = 3;
sequence.deps.tlFrameCount = 6;
const sequenceResult = await sequence.api.exportDepthVideo();
const ranges = () => sequence.encodes.map(({ startFrame, endFrame, passKind }) => [startFrame, endFrame, passKind]);
assert.deepEqual(ranges(), [[0, 5, "depth"]]);
assert.equal(sequenceResult.frameCount, 6);
assert.deepEqual(sequence.downloads, ["blocking-depth.mp4"]);
assert.ok(sequence.statuses.some(s => s.stage === "depth" && s.completedFrames === 6 && s.frameCount === 6));
sequence.deps.tlFrameCount = 3;
sequence.deps.tlFrame = 0;
await sequence.api.exportDepthVideo();
assert.deepEqual(ranges().at(-1), [0, 3, "depth"], "include the last cut even if the clock is shorter");
await sequence.api.exportDepthVideo("shot-1");
assert.deepEqual(ranges().at(-1), [2, 3, "depth"], "only an explicit shot id limits the range");
assert.equal(await sequence.api.exportDepthVideo("missing"), null);
assertPaired(sequence, 3);
console.log("PASS depth covers the timeline from either cut and honors an explicit shot id");

// The reference is a direct local MP4. Retry keeps the original aspect and cuts.
{
	const run = fixture(), before = editor(run);
	run.deps.tlFrameCount = 6;
	run.deps.shotOutput = { width: 1920, height: 1080 };
	run.deps.encodeError = new Error("test encoder failure");
	const first = run.api.exportReferenceVideo();
	assert.equal(run.api.job.request.kind, "ai_reference");
	assert.equal(await run.api.exportShotVideo(), null);
	await first;
	assert.equal(run.status.phase, "failed");
	assert.deepEqual(run.downloads, []);
	run.deps.shots = [];
	run.deps.shotOutput = { width: 1080, height: 1920 };
	run.deps.encodeError = null;
	const result = await run.api.retryExport();
	assert.equal(result.frameCount, 6);
	assert.deepEqual(run.downloads, ["reference.mp4"]);
	assert.deepEqual(run.targets.map(t => t.output), Array(2).fill({ width: 1280, height: 720 }));
	const { startFrame, endFrame, width, height, decorate } = run.encodes.at(-1);
	assert.deepEqual([startFrame, endFrame, width, height], [0, 5, 1280, 720]);
	const pixels = new Uint8ClampedArray(width * height * 4);
	pixels.fill(255, 0, width * 12 * 4);
	const firstFrame = decorate(0, pixels).slice();
	assert.notDeepEqual(decorate(1, pixels), firstFrame);
	assert.deepEqual(decorate(2, pixels), firstFrame, "the second cut resets the cycle on retry");
	assert.equal(await run.api.exportReferenceVideo(), null, "no reference export without shots");
	assert.deepEqual(editor(run), before);
	assert.ok(run.targets.every(t => t.disposed));
	assertPaired(run, 2);
}
console.log("PASS the reference MP4 keeps all cuts, timing, dimensions and editor state through retry");

const depth = fixture();
const beforeDepth = editor(depth);
const depthFrame = depth.signal("status", (status) => status.stage === "depth");
const depthRun = depth.api.exportDepthVideo();
await depthFrame;
assert.deepEqual(editor(depth), beforeDepth, "depth prepass restores camera and bones before yielding");
depth.api.stopShotRecording();
await bounded(depthRun);
assert.equal(depth.status.phase, "cancelled");
assert.equal(depth.encodes.length, 0, "cancelled prepass never starts encoding");
assert.equal(depth.downloads.length, 0);
assert.ok(depth.targets.every((target) => target.disposed));
assert.equal(depth.api.job, null);
assertPaired(depth, 1);
console.log("PASS cancellable depth prepass restores camera/bones and releases capture before encoding");

// Stop during encoding: the "Cancelling…" status is UI only, so the cancelled
// attempt still reports the stage and frame share it stopped at.
const stopped = fixture();
stopped.deps.encodeGate = deferred();
const encodeEntered = stopped.signal("encode");
const stoppedRun = stopped.api.exportShotVideo();
const encodeOptions = await encodeEntered;
encodeOptions.onPhase({ phase: "encoding", cancellable: true });
encodeOptions.onFrame({ index: 4, frameCount: 10 });
stopped.api.stopShotRecording();
stopped.deps.encodeGate.resolve();
await bounded(stoppedRun);
const stoppedEnd = stopped.lifecycle.find(({ event }) => event === "export:attempt_cancelled");
assert.deepEqual([stoppedEnd?.props.stage, stoppedEnd?.props.progress], ["encoding", "26-50"], "Stop keeps the stage and progress it interrupted");
assertPaired(stopped, 1);
console.log("PASS a stopped export reports the stage and progress it was stopped at, not the cancelling message");

const render = fixture();
const beforeRender = editor(render);
render.deps.renderError = new Error("renderer lost");
await render.api.exportShotVideo();
assert.equal(render.status.code, "render_failed");
assert.deepEqual(editor(render), beforeRender);
assert.ok(render.targets.every((target) => target.disposed));
render.deps.renderError = null;
await render.api.retryExport();
assert.equal(render.status.phase, "completed");
assertPaired(render, 2);

const pack = fixture();
pack.deps.downloadFailure = (name) => name.includes("shot-2-");
await pack.api.exportKeyframePacks(true);
assert.equal(pack.status.phase, "failed");
assert.equal(pack.downloads.length, 1);
assert.equal(pack.status.handedOff, 1);
const firstPack = pack.downloads[0];
pack.deps.downloadFailure = null;
await pack.api.retryExport();
assert.equal(pack.status.phase, "completed");
assert.equal(pack.downloads.filter((name) => name === firstPack).length, 1);
assert.equal(pack.downloads.length, 2);
assertPaired(pack, 2);
assert.equal(pack.legacy.includes("export:video_succeeded"), false, "pack clip has no nested legacy video success");
console.log("PASS partial all-shot handoff retries only remaining packs without nested attempts/downloads");

const archiveCancel = fixture();
const archiving = archiveCancel.signal("status", (status) => status.stage === "archive");
const archiveRun = archiveCancel.api.exportKeyframePacks();
await archiving;
archiveCancel.api.stopShotRecording();
await bounded(archiveRun);
assert.equal(archiveCancel.status.phase, "cancelled");
assert.equal(archiveCancel.downloads.length, 0);
assert.ok(archiveCancel.targets.every((target) => target.disposed));
assertPaired(archiveCancel, 1);

console.log("PASS pack cancellation and renderer recovery");
console.log("all export recovery seam checks PASS");
