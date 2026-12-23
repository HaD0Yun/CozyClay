// A motion a 3.x project carries plays in this editor from the frames written in the file.
import assert from "node:assert/strict";
import { lostMotions, savedTake, savedTracks } from "../src/domains/motion/saved-take.js";
import { skeletonFor } from "../src/motion3/rigs/index.js";

const rig = "x-bot-tpose", bones = skeletonFor(rig).names, F = 5, hip = bones.indexOf("Hips");
const encode = values => Buffer.from(Float32Array.from(values).buffer).toString("base64");
// The hips walk along world X from (2, 0.9, 1), every bone unturned.
const raw = { schema: "cozyclay.raw-track.v1", rig, fps: 24, frames: F, bones, scale: 0.5,
	rot: encode(Array.from({ length: F * bones.length }, () => [0, 0, 0, 1]).flat()),
	hips: encode(Array.from({ length: F }, (_, f) => [2 + f, 0.9, 1]).flat()),
	objects: { cup: { pos: encode(Array.from({ length: F }, (_, f) => [f, 1, 0]).flat()), quat: encode(Array.from({ length: F }, () => [0, 0, 0, 1]).flat()), vis: Buffer.from([0, 1, 1, 1, 1]).toString("base64") } } };
const source = (patch = {}) => ({ schema: "cozyclay.take.v3", rig, spec: { frames: F, raw }, placement: { position: [1, 0, 0.5], yaw: 90 }, ...patch });
const near = (a, b, text) => a.forEach((v, i) => assert.ok(Math.abs(v - b[i]) < 1e-5, text + ": " + [...a] + " is not " + b));

const take = savedTake(source());
assert.equal(take.frameCount, F);
// The placement is in the world, the track in the size of its body: (1, 0, 0.5) / 0.5 is (2, 0, 1).
near(take.hips.slice(0, 3), [0, 0.9, 0], "the figure starts on its own place");
near(take.hips.slice(12, 15), [0, 0.9, 4], "a character turned to 90 degrees walks along its own Z");
near(take.rot.slice(hip * 4, hip * 4 + 4), [0, -Math.SQRT1_2, 0, Math.SQRT1_2], "the hips lose the turn the figure has already");
const tracks = savedTracks([{ id: "char-1", motionTake: source() }]);
near(tracks.get("cup").pos.slice(6, 9), [2, 1, 0], "a carried thing stays in the world");
assert.deepEqual([...tracks.get("cup").vis], [0, 1, 1, 1, 1]);

const fixed = savedTake(source({ baked: [{ bones: ["Hips"], frames: [2], rot: [0, 0, 0, 1], hips: [7, 7, 7] }] }));
near(fixed.hips.slice(6, 9), [7, 7, 7], "a fix by hand is part of the motion");
const slow = savedTake(source({ edit: [{ id: "a", sourceStart: 0, sourceEnd: F - 1, speed: 0.5 }] }));
assert.equal(slow.frameCount, F * 2, "half the speed takes twice the frames");
near(slow.hips.slice(-3), [0, 0.9, 4], "and ends where the motion ends");

const warn = console.warn;
console.warn = () => {};
const recipe = source({ spec: { frames: F, use: [] } }), damaged = source({ spec: { frames: F, raw: { ...raw, hips: raw.hips.slice(8) } } });
assert.equal(savedTake(null), null);
assert.equal(savedTake(damaged), null);
assert.equal(lostMotions({ scenes: [{ stage: { characters: [{}, { motionTake: source() }, { motionTake: recipe }, { motionTake: damaged }] } }] }), 2, "a recipe and a damaged track are told, a playable one is not");
console.warn = warn;
console.log("PASS saved motions: place, turn, size, carried things, hand fixes and speed; what cannot play is counted");
