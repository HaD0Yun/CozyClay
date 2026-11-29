#!/usr/bin/env node
// sampleAt: frame-addressed playback is deterministic, side-effect free, uses
// one shared camera shape, does not depend on render pacing, honours partial
// rail ranges and samples motion roots.
import { buildFollowTrack, followFixedTimestep } from "../src/camera-follow.js";
import { sampleAt } from "../src/sample-at.js";
import { fovToFocalMm } from "../src/shot.js";

let failures = 0;
function expect(name, condition, detail = "") {
	if (condition) {
		console.log(`PASS ${name}`);
		return;
	}
	failures += 1;
	console.log(`FAIL ${name}${detail ? ` — ${detail}` : ""}`);
}

const FPS = 24;
const FRAME_COUNT = 97;
const TURN_FRAME = 48;
const SHARED_KEYS = "pos,yaw,pitch,fovDeg,focalMm,sensorId";

// The subject walks forward along z, then turns 90 degrees and walks along x.
const subjectTrack = Array.from({ length: FRAME_COUNT }, (_, frame) => (
	frame < TURN_FRAME
		? { x: 0, z: frame / FPS }
		: { x: (frame - TURN_FRAME) / FPS, z: TURN_FRAME / FPS }
));
const cameraTrack = buildFollowTrack(subjectTrack, FPS);
const shot = { startFrame: 0, endFrame: 96, cameraKeys: [], camera: { mode: "follow" } };
const scene = {
	frameCount: FRAME_COUNT,
	fps: FPS,
	subject: { x: 0, z: 0 },
	subjectTrack,
	cameraTrack,
	fovDeg: 48,
	sensorId: "super35",
	filmback: { aspectRatio: 2.39 },
};

const TOLERANCE = 1e-9;
const near = (a, b) => Math.abs(a - b) <= TOLERANCE;

function sameCamera(a, b) {
	if (a === null && b === null) return true;
	if (!a || !b) return false;
	return near(a.pos.x, b.pos.x) && near(a.pos.y, b.pos.y) && near(a.pos.z, b.pos.z)
		&& near(a.yaw, b.yaw) && near(a.pitch, b.pitch)
		&& near(a.fovDeg, b.fovDeg) && near(a.focalMm, b.focalMm)
		&& a.sensorId === b.sensorId;
}

function sameSubject(a, b) {
	if (a === null && b === null) return true;
	if (!a || !b) return false;
	return near(a.x, b.x) && near(a.z, b.z);
}

function sameState(a, b) {
	return near(a.frame, b.frame)
		&& a.motionFrame === b.motionFrame
		&& sameSubject(a.subject, b.subject)
		&& sameCamera(a.camera, b.camera);
}

{
	// Given: one follow shot and its scene, recorded before sampling.
	const before = JSON.stringify({ scene, shot });

	// When: the same frame is addressed twice.
	const first = sampleAt(scene, shot, 61);
	const second = sampleAt(scene, shot, 61);

	// Then: both answers agree, own their values and leave the inputs alone.
	expect("same frame returns frame-accurate state", sameState(first, second));
	expect(
		"samples own their nested values",
		first !== second
			&& first.subject !== second.subject
			&& first.camera !== second.camera
			&& first.camera.pos !== second.camera.pos,
	);
	expect("sampling does not mutate scene or shot", JSON.stringify({ scene, shot }) === before);
	const keys = Object.keys(first.camera).join(",");
	expect("camera uses the complete shared shape", keys === SHARED_KEYS, keys);
	expect("sensorId is available before the filmback producer lands", first.camera.sensorId === "super35");
	expect(
		"follow camera derives focalMm on the selected sensor",
		near(first.camera.focalMm, fovToFocalMm(48 * Math.PI / 180, "super35", 2.39)),
		String(first.camera.focalMm),
	);
}

function paceStates(renderFps) {
	const states = [];
	const lastTick = Math.ceil(96 * renderFps / FPS);
	let previous = null;
	for (let tick = 0; tick <= lastTick; tick += 1) {
		const frame = Math.min(96, Math.floor(tick * FPS / renderFps + 1e-9));
		if (frame === previous) continue;
		previous = frame;
		states.push(sampleAt(scene, shot, frame));
	}
	return states;
}

{
	// Given: the same timeline rendered at two display rates.
	const at24 = paceStates(24);
	const at60 = paceStates(60);

	// Then: both visit the same frames with the same states.
	expect(
		"24fps and 60fps render pacing produce frame-accurate states",
		at24.length === at60.length && at24.every((state, index) => sameState(state, at60[index])),
		`${at24.length} vs ${at60.length}`,
	);
}

{
	// Given: a keyed shot with one authored key.
	const keyShot = {
		camera: { mode: "keys" },
		cameraKeys: [{ frame: 12, framing: { pos: { x: 1, y: 2, z: 3 }, yaw: 0.2, pitch: -0.1, fovDeg: 35 } }],
	};

	// When: playback addresses the key's frame.
	const keyed = sampleAt(scene, keyShot, 12);

	// Then: the key camera has the follow camera's shape and its own FOV.
	const keys = Object.keys(keyed.camera).join(",");
	expect("key and follow cameras share one shape", keys === SHARED_KEYS, keys);
	expect("key camera keeps its authored FOV", keyed.camera.fovDeg === 35, String(keyed.camera.fovDeg));
}

{
	// Given: a rail-mode shot whose rail schedule only owns frames 20..40.
	const railShot = {
		startFrame: 0,
		endFrame: 80,
		camera: {
			mode: "rail",
			cameraRail: [{ x: 0, z: 0 }, { x: 1, z: 1 }],
			railFollow: { mode: "range", startFrame: 20, endFrame: 40 },
		},
		cameraKeys: [
			{ frame: 0, framing: { pos: { x: 100, y: 1, z: 200 }, yaw: 0, pitch: 0, fovDeg: 40 } },
			{ frame: 10, framing: { pos: { x: 110, y: 1, z: 210 }, yaw: 0, pitch: 0, fovDeg: 40 } },
			{ frame: 50, framing: { pos: { x: 150, y: 1, z: 250 }, yaw: 0, pitch: 0, fovDeg: 40 } },
			{ frame: 80, framing: { pos: { x: 180, y: 1, z: 280 }, yaw: 0, pitch: 0, fovDeg: 40 } },
		],
	};
	const railScene = {
		...scene,
		frameCount: 81,
		cameraTrack: Array.from({ length: 81 }, (_, frame) => ({
			pos: { x: 1000 + frame, y: 2, z: 2000 + frame },
			yaw: 0.5,
			pitch: -0.2,
			fovDeg: 55,
		})),
	};

	// When: playback addresses frames on both sides of the rail range.
	const keyedFrames = [0, 10, 50, 80];
	const railFrames = [20, 30, 40];

	// Then: keyed frames retain their authored cameras and active rail frames
	// read the precomputed rail samples.
	expect(
		"partial rail range uses keyed cameras outside its authored range",
		keyedFrames.every((frame) => sampleAt(railScene, railShot, frame).camera.pos.x === 100 + frame),
		keyedFrames.map((frame) => `${frame}:${sampleAt(railScene, railShot, frame).camera.pos.x}`).join(", "),
	);
	expect(
		"partial rail range uses rail track samples inside its authored range",
		railFrames.every((frame) => sampleAt(railScene, railShot, frame).camera.pos.x === 1000 + frame),
		railFrames.map((frame) => `${frame}:${sampleAt(railScene, railShot, frame).camera.pos.x}`).join(", "),
	);
}

{
	// Given: a three-frame clip whose root walks along x, placed at (4, -2)
	// and turned 90 degrees.
	const motion = {
		frames: 3,
		anchorFrame: 0,
		anchorX: 4,
		anchorZ: -2,
		rotationDeg: 90,
		rootPos: new Float32Array([0, 0, 0, 1, 0, 0, 2, 0, 0]),
	};

	// When: playback addresses the clip's last frame.
	const { subject } = sampleAt({ frameCount: 3, motion }, null, 2);

	// Then: the subject stands where the turned root puts it.
	expect(
		"motion root is sampled as scene state",
		Boolean(subject) && near(subject.x, 4) && near(subject.z, -4),
		JSON.stringify(subject),
	);
}

expect("follow spring uses one fixed authored-frame timestep", followFixedTimestep(24) === 1 / 24);

if (failures > 0) process.exit(1);
console.log("all sample-at checks PASS");
