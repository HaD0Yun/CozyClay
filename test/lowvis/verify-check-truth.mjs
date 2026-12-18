#!/usr/bin/env node
// What the agent's checks show of a lowvis take is the take that is installed (eight agent turns read a playing take
// as frozen and made it again):
// - verify_result's views, beats and trace and frame_shot over "shot" read a raw take's own track (rawCompile), not a
//   compile of its spec, which has no keys and drew a figure standing at the origin.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { TRACK_RIG, clipTrack } from "../../src/kernel/lowvis-kernel.js";
import { encodeRawTrack, decodeRawTrack } from "../../src/kernel/raw-track.js";
import { placedTake } from "../../src/kernel/motion-kernel.js";
import { rawCompile } from "../../src/kernel/motion-held.js";
import { skeletonFor } from "../fixtures/rig-pose.mjs";
import { studioVisual } from "../../src/studio-motion-visual.js";

const check = (name, fn) => { fn(); console.log(`PASS ${name}`); };
const near = (a, b, tol, what) => a.forEach((v, i) => assert.ok(Math.abs(v - b[i]) < tol, `${what}: ${a.map(x => x.toFixed(3))} vs ${b.map(x => x.toFixed(3))}`));


// the push clip: one figure walks 2 m and pushes a box; installed as motion.v4.install does it, standing where it starts
const clip = JSON.parse(readFileSync(new URL("../../public/lowvis/clips/pi/push.json", import.meta.url), "utf8"));
const sk = skeletonFor(TRACK_RIG), encoded = encodeRawTrack(clipTrack(clip, 0)), F = clip.frameCount;
const placement = { position: [clip.characters[0].pos[0], 0, clip.characters[0].pos[2]], yaw: 0 };
const take = placedTake(decodeRawTrack(encoded, sk), placement, { spec: { schema: "cozyclay.motion-spec.v1", fps: 24, frames: F, label: "push", raw: encoded }, prompt: "push" });
const clipHips = f => [0, 1, 2].map(k => clip.characters[0].pos[f * 17 * 3 + k]);

check("a raw take is read as its own track: the Hips go where the clip has them, in the world", () => {
	const r = rawCompile(take, []);
	assert.ok(r && r.out.frames.length === F);
	for (const f of [0, Math.floor(F / 2), F - 1]) near(r.out.frames[f].s.P[sk.index.Hips], clipHips(f), 1e-3, `Hips at frame ${f}`);
	assert.ok(Math.abs(clipHips(F - 1)[2] - clipHips(0)[2]) > 1.5, "the clip travels");
	assert.equal(rawCompile({ ...take, spec: { ...take.spec, raw: undefined } }, []), null, "a take without raw is left to the spec compile");
});

check("verify_result's trace of a raw take plots its hands, which move", () => {
	const s = { characters: [{ id: "man", model: TRACK_RIG, x: placement.position[0], z: placement.position[2], rot: 0 }], targets: new Map([["man", { motion: take }]]),
		objects: [], frameCount: F, revision: 1 };
	const result = { receiptId: null, visualRefs: [] };
	studioVisual({ targets: ["man"], visual: "trace" }, { s, receipt: null, result, images: new Map(), ports: { encodePng: () => "data:image/png;base64," } });
	const hand = result.visualRefs[0].series.find(row => row.name === "hand_l.y");
	assert.ok(hand.max - hand.min > 0.2, `the left hand rises and falls: ${JSON.stringify(hand)}`);
});

console.log("verify-check-truth: all checks passed");
