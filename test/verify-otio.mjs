#!/usr/bin/env node
// The OTIO cut list: per-shot metadata, the committed snapshot, gaps between
// clips on one 24 fps track, and refusal of overlapping shots.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { serializeOtio, shotMetadata, shotsToOtio } from "../src/otio.js";

const baseScene = {
	name: "Courtyard",
	frameCount: 96,
	filmback: { sensorId: "fullFrame", aspectRatio: 16 / 9 },
	cameraAnchor: { x: 0, z: 0 },
};

function keyedShot(id, name, startFrame, endFrame, x, focalMm) {
	return {
		id,
		name,
		startFrame,
		endFrame,
		camera: { mode: "keys" },
		cameraKeys: [{ id: `${id}-key`, frame: startFrame, framing: { pos: { x, y: 1.5, z: 4 }, yaw: 0, pitch: -0.1, fovDeg: 45, focalMm } }],
	};
}

const shots = [
	keyedShot("shot-a", "Arrival", 12, 35, 1, 50),
	keyedShot("shot-b", "Reaction", 48, 95, -2, 85),
];

// 1. Metadata of one shot from a populated scene.
const populated = {
	...baseScene,
	activeCharacterId: "hero",
	subjectTrack: Array.from({ length: 96 }, (_, f) => ({ x: f / 10, z: -f / 20 })),
	characters: [
		{ id: "hero", model: "y-bot-tpose", subject: "Lead", x: 0, y: 0.1, z: 0, rot: 15, scale: 1.1 },
		{ id: "hidden-extra", hidden: true, x: 8, z: 8 },
	],
	objects: [
		{ id: "chair", name: "Chair", renderer: "cylinder", x: 2, y: 0, z: -1, rot: 30, rotX: 5, rotZ: -2, scaleX: 1, scaleY: 1.2, scaleZ: 0.8 },
		{ id: "crate", hidden: true, x: 1, y: 0, z: 1 },
		{ id: "cup", parent: "crate", x: 1, y: 1, z: 1 },
	],
};
const sceneBefore = JSON.stringify(populated);
const shotBefore = JSON.stringify(shots[0]);
const meta = shotMetadata(populated, shots[0]);
assert.deepEqual(Object.keys(meta.camera), ["pos", "yaw", "pitch", "fovDeg", "focalMm", "sensorId"]);
assert.deepEqual(meta.range, { startFrame: 12, endFrame: 35, fps: 24 });
assert.equal(meta.lens.focalMm, 50);
assert.equal(meta.lens.sensorId, "fullFrame");
assert.ok(Math.abs(meta.lens.verticalApertureMm - 20.25) < 1e-9, `vertical aperture ${meta.lens.verticalApertureMm}`);
assert.equal(meta.blocking.length, 2, "the hidden character, the hidden crate and the cup under it are left out");
assert.deepEqual(meta.blocking.map((entry) => entry.id), ["hero", "chair"]);
const hero = meta.blocking[0];
assert.ok(Math.abs(hero.pos.x - 1.2) < 1e-9, `hero x ${hero.pos.x}`);
assert.equal(hero.pos.y, 0.1);
assert.ok(Math.abs(hero.pos.z - -0.6) < 1e-9, `hero z ${hero.pos.z}`);
assert.deepEqual(meta.blocking[1].rotationDeg, { x: 5, y: 30, z: -2 });
assert.equal(JSON.stringify(populated), sceneBefore, "shotMetadata leaves the scene alone");
assert.equal(JSON.stringify(shots[0]), shotBefore, "shotMetadata leaves the shot alone");

// 2. The serialized cut list matches the committed snapshot byte for byte.
const snapshotScene = {
	...baseScene,
	blocking: [{ kind: "character", id: "hero", pos: { x: 0, y: 0, z: 0 }, yawDeg: 0, scale: 1 }],
};
const expected = readFileSync(new URL("./snapshots/courtyard-cut-list.otio", import.meta.url), "utf8");
assert.equal(serializeOtio(snapshotScene, shots), expected);

// 3. Timeline layout: gaps fill the frames between clips.
const timeline = shotsToOtio(snapshotScene, shots);
assert.equal(timeline.tracks.children.length, 1);
const items = timeline.tracks.children[0].children;
const clips = items.filter((item) => item.OTIO_SCHEMA === "Clip.1");
assert.equal(clips.length, shots.length);
const durations = items.map((item) => item.source_range.duration.value);
assert.deepEqual(durations, [12, 24, 12, 48]);
assert.equal(durations.reduce((sum, value) => sum + value, 0), 96);
for (const clip of clips) {
	const range = clip.source_range;
	assert.equal(range.start_time.value, 0);
	assert.equal(range.start_time.rate, 24);
	assert.equal(range.duration.rate, 24);
	const shotRange = clip.metadata.cozyclay.range;
	assert.equal(shotRange.endFrame - shotRange.startFrame + 1, range.duration.value);
}
assert.deepEqual(clips.map((clip) => clip.source_range.duration.value), [24, 48]);
assert.deepEqual(timeline.metadata.cozyclay, { metersPerUnit: 1, upAxis: "Y", fps: 24, startTimecode: "00:00:00:00" });

// 4. Overlapping shots are refused.
const overlapping = [
	{ ...shots[0], startFrame: 20, cameraKeys: [{ ...shots[0].cameraKeys[0], frame: 20 }] },
	{ ...shots[1], startFrame: 30, cameraKeys: [{ ...shots[1].cameraKeys[0], frame: 30 }] },
];
assert.throws(() => shotsToOtio(snapshotScene, overlapping), /overlaps/);

const shotFrames = clips.reduce((sum, clip) => sum + clip.source_range.duration.value, 0);
console.log(`OTIO cut list verified: ${clips.length} clips, ${shotFrames} shot frames, ${timeline.global_start_time.rate} timeline fps`);
