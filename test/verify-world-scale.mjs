#!/usr/bin/env node
// Each world scale must reach the clamps that read it. The scale is fixed when
// the modules load, so every scale is measured in its own child process: this
// script runs itself again in probe mode, which prints one JSON measurement.
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { fileURLToPath } from "node:url";

const PROBE_FLAG = "--probe";

async function probe(scaleName) {
	// The query must be in place before world-scale.js loads and reads it.
	if (scaleName) globalThis.location = { search: `?world=${encodeURIComponent(scaleName)}` };
	const { WORLD, WORLD_SCALE } = await import("../src/world-scale.js");
	const { elementByPath } = await import("../src/studio-elements.js");
	const { normalizeSceneObject } = await import("../src/scene-objects.js");
	const { createObjectPath } = await import("../src/object-path.js");
	const { createShotAuthoringDocument } = await import("../src/shot-authoring.js");
	const { validateStudioSchema } = await import("../src/studio-agent-protocol.js");
	const { studioActionDeclaration } = await import("../src/studio-actions.js");

	const far = WORLD.position * 10;
	const tower = normalizeSceneObject({ id: "tower", renderer: "cube", x: far, y: far, z: -far, scaleX: far, scaleY: far, scaleZ: far });
	const path = createObjectPath({ points: [{ x: -far, y: far, z: 0 }, { x: far, y: 0, z: 0 }] });
	const document = createShotAuthoringDocument({
		frameCount: 48,
		shots: [{ id: "s", startFrame: 0, endFrame: 47, cameraKeys: [], camera: { mode: "rail", followCam: { maxDollySpeed: far } } }],
	});
	const railSchema = studioActionDeclaration("shot.setCameraRail").input;
	const railAccepts = (height) => {
		try {
			validateStudioSchema(railSchema, { shotId: "s", points: [{ x: 0, z: 0 }, { x: 1, z: 0 }], height, aimHeight: height });
			return true;
		} catch {
			return false;
		}
	};
	return {
		scale: WORLD_SCALE,
		world: WORLD,
		characterMax: elementByPath("character.position").max,
		objectMax: elementByPath("object.position").max,
		objectScaleMax: elementByPath("object.scale").max.x,
		tower: { x: tower.x, y: tower.y, z: tower.z, scaleX: tower.scaleX },
		path: path.points.map(({ x, y }) => ({ x, y })),
		dollySpeed: document.shots[0].camera.followCam.maxDollySpeed,
		railAtTop: railAccepts(WORLD.railHeight),
		railAboveTop: railAccepts(WORLD.railHeight + 1),
	};
}

function measure(scaleName) {
	const args = [fileURLToPath(import.meta.url), PROBE_FLAG];
	if (scaleName) args.push(scaleName);
	return JSON.parse(execFileSync(process.execPath, args, { encoding: "utf8" }));
}

const flagAt = process.argv.indexOf(PROBE_FLAG);
if (flagAt !== -1) {
	process.stdout.write(JSON.stringify(await probe(process.argv[flagAt + 1])));
	process.exit(0);
}

const room = measure();
assert.equal(room.scale, "room");
assert.deepEqual(room.world, {
	position: 240,
	scale: 100,
	pathHeight: 60,
	railHeight: 240,
	cameraFar: 100,
	horizon: { near: 55, far: 95 },
	dollySpeed: 40,
});
assert.deepEqual(room.characterMax, { x: 240, y: 240, z: 240 });
assert.deepEqual(room.objectMax, { x: 240, y: 240, z: 240 });
assert.equal(room.objectScaleMax, 100);
assert.deepEqual(room.tower, { x: 240, y: 240, z: -240, scaleX: 100 });
assert.deepEqual(room.path, [{ x: -240, y: 60 }, { x: 240, y: 0 }]);
assert.equal(room.dollySpeed, 40);
assert.equal(room.railAtTop, true);
assert.equal(room.railAboveTop, false);
assert.equal(room.world.railHeight, room.world.position, "a rail reaches as high as anything the room can hold (#1391)");
console.log("PASS the room scale reaches every clamp that reads it");

const large = measure("large");
assert.equal(large.scale, "large");
assert.deepEqual(large.tower, { x: 3000, y: 3000, z: -3000, scaleX: 3000 });
assert.deepEqual(large.path, [{ x: -3000, y: 3000 }, { x: 3000, y: 0 }]);
assert.equal(large.dollySpeed, 1000);
assert.equal(large.railAtTop, true);
assert.equal(large.railAboveTop, false);
assert.equal(large.world.railHeight, large.world.position, "a rail reaches as high as anything the large scale can hold");
assert.ok(large.world.horizon.far < large.world.cameraFar, "the horizon fog closes before the far plane");
console.log("PASS the large scale opens a full-size exterior to the same clamps");

const unknown = measure("planet");
assert.equal(unknown.scale, "room");
console.log("PASS an unknown scale name falls back to the room");
