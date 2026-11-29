#!/usr/bin/env node
// The two world scales (src/world-scale.js) reach every clamp that reads
// them. The scale is read once when the modules load, so each scale is probed
// in its own child process.
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { fileURLToPath } from "node:url";

const self = fileURLToPath(import.meta.url);

if (process.argv[2] === "--probe") {
	const name = process.argv[3];
	if (name) globalThis.location = { search: `?world=${name}` };
	const { WORLD, WORLD_SCALE } = await import("../src/world-scale.js");
	const { elementByPath } = await import("../src/studio-elements.js");
	const { normalizeSceneObject } = await import("../src/scene-objects.js");
	const { createObjectPath } = await import("../src/object-path.js");
	const { createShotAuthoringDocument } = await import("../src/shot-authoring.js");
	const { studioActionDeclaration } = await import("../src/studio-actions.js");
	const { validateStudioSchema } = await import("../src/studio-agent-protocol.js");
	const far = WORLD.position * 10;
	const object = normalizeSceneObject({ id: "tower", renderer: "cube", x: far, y: far, z: -far, scaleX: far, scaleY: far, scaleZ: far });
	const path = createObjectPath({ points: [{ x: -far, y: far, z: 0 }, { x: far, y: 0, z: 0 }] });
	const document = createShotAuthoringDocument({ shots: [{ id: "s", name: "S", startFrame: 0, endFrame: 47, cameraKeys: [], camera: { mode: "rail", followCam: { maxDollySpeed: far } } }] });
	const railInput = studioActionDeclaration("shot.setCameraRail").input;
	const accepts = (h) => {
		try {
			validateStudioSchema(railInput, { shotId: "s", points: [{ x: 0, z: 0 }, { x: 1, z: 0 }], height: h, aimHeight: h });
			return true;
		} catch {
			return false;
		}
	};
	console.log(JSON.stringify({
		scale: WORLD_SCALE,
		world: WORLD,
		characterMax: elementByPath("character.position").max,
		objectMax: elementByPath("object.position").max,
		objectScaleMax: elementByPath("object.scale").max.x,
		object: { x: object.x, y: object.y, z: object.z, scaleX: object.scaleX },
		path: path.points.map(({ x, y }) => ({ x, y })),
		dolly: document.shots[0].camera.followCam.maxDollySpeed,
		rail: [accepts(WORLD.railHeight), accepts(WORLD.railHeight + 1)],
	}));
	process.exit(0);
}

const probe = (name) => JSON.parse(execFileSync(process.execPath, [self, "--probe", ...(name ? [name] : [])], { encoding: "utf8" }));

const room = probe();
assert.equal(room.scale, "room", "no stored choice and no query is the room");
assert.deepEqual(room.world, { position: 240, scale: 100, pathHeight: 60, railHeight: 30, cameraFar: 100, horizon: { near: 55, far: 95 }, dollySpeed: 40 }, "the room keeps the studio's bounds");
assert.deepEqual(room.characterMax, { x: 240, y: 240, z: 240 }, "a character stays on the 480 m floor");
assert.deepEqual(room.objectMax, { x: 240, y: 240, z: 240 }, "an object stays on the 480 m floor");
assert.equal(room.objectScaleMax, 100, "an object grows to 100 times its size at most");
assert.deepEqual(room.object, { x: 240, y: 240, z: -240, scaleX: 100 }, "an object past the room is clamped back into it");
assert.deepEqual(room.path, [{ x: -240, y: 60 }, { x: 240, y: 0 }], "a path stays on the 480 m floor and 60 m up at most");
assert.equal(room.dolly, 40, "a dolly runs 40 m/s at most");
assert.deepEqual(room.rail, [true, false], "a rail rises 30 m at most");
console.log("PASS the room scale keeps every bound the studio had");

const large = probe("large");
assert.equal(large.scale, "large", "?world=large opens the large scale");
assert.deepEqual(large.object, { x: 3000, y: 3000, z: -3000, scaleX: 3000 }, "an object reaches 3 km and 3000 times its size");
assert.deepEqual(large.path, [{ x: -3000, y: 3000 }, { x: 3000, y: 0 }], "a path reaches 3 km out and 3 km up");
assert.equal(large.dolly, 1000, "a dolly runs 1000 m/s at most");
assert.deepEqual(large.rail, [true, false], "a rail rises to the large scale's crane height and no further");
assert.equal(large.world.railHeight, 600, "the large crane reaches 600 m");
assert.ok(large.world.horizon.far < large.world.cameraFar, "the horizon ends inside the lens's far plane");
console.log("PASS the large scale widens position, scale, path, rail, lens and dolly bounds together");

const planet = probe("planet");
assert.equal(planet.scale, "room", "an unknown scale in the query is ignored");
console.log("PASS an unknown scale falls back to the room");
