#!/usr/bin/env node
// A camera keeps up with a fast subject, from a walk to a car at the room's
// fastest: a rail is where its schedule puts it at every frame (it opens on its
// head and lands on its end, at any speed and on an eased schedule), and the
// aim's lead, which grows with the subject's speed, stays inside the picture
// of the lens the shot renders with. Synthetic subjects only.
import assert from "node:assert/strict";
import { buildRail } from "../src/camera-follow.js";
import { buildShotCameraTracks } from "../src/kernel/camera-cast.js";
import { screenBox } from "../src/camera-hold-body.js";
import { createTiming, timingProgress } from "../src/speed-envelope.js";

const FPS = 24, ASPECT = 16 / 9, CHEST = 1.35, SIDE = 4;
const SPEEDS = [1.4, 6, 15, 40];
const path = (kind, v, n) => Array.from({ length: n }, (_, f) => {
	const d = (v * f) / FPS;
	return kind === "straight" ? { x: d, y: CHEST, z: 0 } : { x: 20 * Math.sin(d / 20), y: CHEST, z: 20 * (1 - Math.cos(d / 20)) };
});
// a rail SIDE metres to the subject's right, as long as its path, so the schedule rides abreast of it
const railBeside = (kind, v, n) => {
	const len = (v * (n - 1)) / FPS;
	if (kind === "straight") return [{ x: 0, z: -SIDE }, { x: len, z: -SIDE }];
	const total = len / 20, count = Math.max(2, Math.ceil(total / 0.3) + 1);
	return Array.from({ length: count }, (_, i) => { const a = (total * i) / (count - 1); return { x: (20 + SIDE) * Math.sin(a), z: 20 - (20 + SIDE) * Math.cos(a) }; });
};
const shotOf = (n, camera, followCam = {}) => ({ id: "s", startFrame: 0, endFrame: n - 1, cameraKeys: [],
	camera: { ...camera, followCam: { distance: SIDE, height: 1.6, response: 0.7, lead: 0.25, railStartMode: "head", pitchOffsetDeg: 0, orbitOffsetDeg: 0, ...followCam } } });
const tracks = (subject, shot, fovDeg = 45) => buildShotCameraTracks({ shots: [shot], subjectTrack: subject, fps: FPS, fovDeg, filmback: { aspectRatio: ASPECT }, aimAt: (id, f) => subject[f] });
/** the subject's furthest reach from the picture's middle (1 is the edge), and the frames it is outside */
const picture = (track, subject, fovDeg) => {
	let worst = 0, out = 0;
	track.forEach((sample, f) => {
		const box = screenBox(sample, [[subject[f].x, subject[f].y, subject[f].z]], { tanV: Math.tan(((sample.fovDeg ?? fovDeg) * Math.PI) / 360), aspect: ASPECT });
		const reach = box ? Math.max(Math.abs(box.xMin), Math.abs(box.yMin)) : Infinity;
		worst = Math.max(worst, reach);
		if (!(reach <= 1)) out += 1;
	});
	return { worst, out };
};

// 1. The rail rides its schedule: no frame behind it, none short of the rail's end.
const eased = { cuts: [], envelopes: [[0.3, 1, 1.7, 1, 0.3]] };
const lag = [];
for (const kind of ["straight", "curve"]) for (const n of [48, 192]) for (const v of SPEEDS) for (const aimed of [false, true]) for (const timing of [null, eased]) {
	const subject = path(kind, v, n), cameraRail = railBeside(kind, v, n), rail = buildRail(cameraRail);
	const track = tracks(subject, shotOf(n, { mode: "rail", cameraRail, ...(aimed ? { aim: { ids: ["c"] } } : {}), ...(timing ? { dollyTiming: timing } : {}) }));
	const schedule = createTiming(timing);
	// an aimless rail's distance pull may move it off the schedule in the middle of the move (35 % within 2.5 m), never at its ends
	const behind = Math.max(...track.map((sample, f) => (aimed ? rail.length * timingProgress(schedule, f / (n - 1)) - sample.s : 0)));
	const endShort = rail.length - track.at(-1).s;
	lag.push({ kind, n, v, aimed, timing: !!timing, behind, endShort });
	assert.equal(track[0].s, 0, `${kind} ${n}f ${v} m/s opens on the rail's head`);
	assert.ok(endShort < 0.01, `${kind} ${n}f ${v} m/s${aimed ? " aimed" : ""}${timing ? " eased" : ""}: ends ${endShort.toFixed(3)} m short of a ${rail.length.toFixed(1)} m rail`);
	assert.ok(behind < 0.01, `${kind} ${n}f ${v} m/s${aimed ? " aimed" : ""}${timing ? " eased" : ""}: ${behind.toFixed(3)} m behind its schedule`);
}

// 2. A long lens keeps a fast subject in its picture, on a rail beside it and behind it on a free follow.
const picked = [];
for (const mm of [50, 85, 135]) for (const kind of ["straight", "curve"]) for (const v of SPEEDS) {
	const n = 96, subject = path(kind, v, n), cameraRail = railBeside(kind, v, n);
	for (const [name, camera] of [["rail", { mode: "rail", cameraRail, focalMm: mm }], ["rail aimed", { mode: "rail", cameraRail, focalMm: mm, aim: { ids: ["c"] } }]]) {
		const seen = picture(tracks(subject, shotOf(n, camera)), subject, 45);
		picked.push({ name, mm, kind, v, ...seen });
		assert.equal(seen.out, 0, `${name} ${mm} mm ${kind} ${v} m/s: the subject is outside the picture on ${seen.out} frames (reach ${seen.worst.toFixed(2)})`);
		assert.ok(seen.worst <= 0.55, `${name} ${mm} mm ${kind} ${v} m/s: the lead carries the subject ${seen.worst.toFixed(2)} of the way to the edge`);
	}
	const fovDeg = (2 * Math.atan(24 * (9 / 16) / (2 * mm)) * 180) / Math.PI; // a scene lens about as long
	const follow = picture(tracks(subject, shotOf(n, { mode: "follow" }, { distance: 3 }), fovDeg), subject, fovDeg);
	assert.equal(follow.out, 0, `follow ${mm} mm ${kind} ${v} m/s: outside on ${follow.out} frames`);
}

// 3. A wide lens leaves a walk's framing as it was: the lead bound is the old angle there.
const walk = path("straight", 1.4, 96), walkRail = railBeside("straight", 1.4, 96);
const wide = tracks(walk, shotOf(96, { mode: "rail", cameraRail: walkRail }), 45);
const unbound = tracks(walk, shotOf(96, { mode: "rail", cameraRail: walkRail }), 179);
assert.deepEqual(wide, unbound, "a walk beside a rail frames the same with the default lens as with no lens bound");

const worstLag = Math.max(...lag.map((row) => Math.max(row.behind, row.endShort)));
const worstReach = Math.max(...picked.map((row) => row.worst));
console.log(`verify-camera-fast-subject-framing: ok (${lag.length} rails at 1.4-40 m/s: worst ${worstLag.toFixed(4)} m off schedule; ${picked.length} long-lens rails: subject at most ${worstReach.toFixed(2)} of the way to the edge)`);
