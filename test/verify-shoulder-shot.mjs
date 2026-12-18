import assert from "node:assert/strict";
import { test } from "node:test";
import { STUDIO_TOOL_SCHEMAS, validateStudioSchema } from "../src/studio-agent-protocol.js";
import { resolveOverShot, heldReport } from "../src/commands/shot-held.js";
import { skeletonFor } from "../src/kernel/rig-kernel.js";

function scene() {
	const characters = ["y-bot-tpose", "x-bot-tpose"].map((model, index) => ({
		id: index ? "b" : "a", model, x: 1, y: 0, z: index ? 1.5 : 0, rot: index * 180, scale: 1,
	}));
	const raw = { characters, frameCount: 90, view: { frame: 0 }, objects: [], filmback: { sensorId: "fullFrame", aspectRatio: 16 / 9 } };
	const takes = new Map(characters.map(c => {
		const sk = skeletonFor(c.model);
		const keys = [{ f: 0, set: { root: [0, sk.restWorldPos[sk.index.Hips][1], 0] } }];
		return [c.id, { schema: "cozyclay.take.v3", rig: c.model, frameCount: 8, fps: 24, placement: { position: [0, 0, 0], yaw: 0 },
			spec: { schema: "cozyclay.motion-spec.v1", fps: 24, frames: 8, flow: false, keys } }];
	}));
	const ports = { state: () => raw, storeDomain: () => ({ motionFor: id => takes.get(id) }) };
	const shots = [{ id: "master", startFrame: 0, endFrame: 29, cameraKeys: [{ frame: 0, framing: { pos: { x: -3, y: 1, z: 0.7 } } }] }];
	return { raw, shots, ports, takes };
}
const view = (subject, near, start, options = {}) => validateStudioSchema(STUDIO_TOOL_SCHEMAS.frame_shot, {
	subjectIds: [subject], framing: { overShoulderOf: near, ...options }, range: { startFrame: start, endFrameExclusive: start + 30 },
});

test("two installed rigs give opposed views from the master's side of the line, with one subject each", () => {
	const ctx = scene();
	for (const [subject, near, start] of [["a", "b", 30], ["b", "a", 60]]) {
		const { args, held } = resolveOverShot(view(subject, near, start), ctx);
		assert.deepEqual(args.subjectIds, [subject]);
		assert.deepEqual(Object.keys(args.framing), ["exact"]);
		assert.equal(args.over, "shot");
		const { position, focalMm } = args.framing.exact;
		assert.ok(position.x < 1 && (near === "b" ? position.z > 1.5 : position.z < 0));
		assert.ok(focalMm > 0);
		assert.equal(held.frames[0], start);
		assert.equal(held.frames.at(-1), start + 29);
		const shot = { id: subject, startFrame: start, endFrame: start + 29, cameraKeys: [{ frame: start, framing: { pos: position } }] };
		ctx.shots.push(shot);
		const checked = heldReport({ details: { subjectIds: [subject], framing: { pos: position, yaw: 0, pitch: 0, fovDeg: 45 } } }, shot, { ...ctx, over: held });
		assert.deepEqual(checked.held.outOfFrame, held.frames, "the deliberate crop still has whole-body warnings");
		assert.equal(checked.warning.code, "HELD_SHOT");
		assert.deepEqual(checked.held, JSON.parse(JSON.stringify(checked.held)), "omit unasked angles in validated receipts");
	}
	const left = resolveOverShot(view("a", "b", 30, { foregroundSide: "left" }), ctx);
	assert.ok(left.args.framing.exact.position.x > 1, "requested foreground side overrides the master");
});

test("refuse unresolvable over-the-shoulder views before adding a cut", () => {
	const ctx = scene();
	const request = view("a", "b", 30);
	const bad = (overrides, code) => assert.throws(() => resolveOverShot({ ...request, ...overrides }, ctx), { code });
	for (const changes of [{ keyAtFrame: 34 }, { over: "travel" }, { subjectIds: ["b"] }, { subjectIds: ["a", "b"] }]) bad(changes, "INVALID_ARGUMENT");
	bad({ framing: { overShoulderOf: "gone" } }, "STALE_TARGET");
	ctx.raw.characters[1].hidden = true;
	bad({}, "TARGET_NOT_READY");
	ctx.raw.characters[1].hidden = false;
	ctx.takes.delete("b");
	bad({}, "TARGET_NOT_READY");
	assert.equal(ctx.shots.length, 1);
});
