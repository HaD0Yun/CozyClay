#!/usr/bin/env node
// frame_shot over: "travel" (#1453): the rail the Studio lays from the subjects' own path keeps them in the picture at the
// asked size on every frame, beside them where their speed changes, ends where they end, keeps inside a wall, and lays no
// rail for subjects that stay in place; what the answer says (travelChecks) is what the played track (travelTrack) shows.
// The dolly rides it as evenly as the subjects travel: no step of a rail sample, no jump where the path bends, doubles back
// or passes a wall, no turn for a first step's sway.
// Synthetic bodies: a column of joints 1.7 m tall; the camera track is the one playback builds (kernel/camera-cast.js).
import assert from "node:assert/strict";
import { planTravel, travelChecks, travelTrack } from "../src/kernel/bind/camera.js";
import { defaultRailRange } from "../src/camera-rail-schedule.js";
import { buildRail } from "../src/kernel/page-math.js";
import { projectSubject } from "../src/studio-agent-commands.js";
// frame_shot projects the points it is handed with their own clone().project(): the kernel facts module's vectors
import { Vector3 } from "../src/kernel/facts-kernel.js";
import { focalMmToFov } from "../src/shot.js";

const fps = 24, aspect = 16 / 9, focalMm = 35, filmback = { aspectRatio: aspect }, fov = focalMmToFov(focalMm, undefined, aspect), tanV = Math.tan(fov / 2);
const body = (x, z) => [0, 0.4, 0.9, 1.3, 1.7].flatMap(y => [[x - 0.2, y, z], [x + 0.2, y, z], [x, y, z - 0.1]]);
const run = ({ n, at, size = 0.41, turnDeg = 90, boxes = {} }) => {
	const frames = Array.from({ length: n }, (_, f) => f), centres = f => at(Math.max(0, Math.min(n - 1, f)));
	const out = { f0: 0, frames: frames.map(f => ({ s: { P: centres(f).flatMap(([x, z]) => body(x, z)) } })), ctx: { objectsAt: () => boxes } };
	// the rail aims at the middle of its cast's aim points (their chests), as the command lays it
	const aimAt = (_, f) => { const c = centres(f), mean = k => c.reduce((s, p) => s + p[k], 0) / c.length; return { x: mean(0), y: 1.3, z: mean(1) }; };
	const plan = planTravel(out, frames, { tanV, aspect, fraction: size, levelShare: 1.65 / 1.8, turnDeg, fps, limit: 240, aimAt: f => aimAt(null, f) });
	if (!plan.travels) return { plan };
	const shot = { id: "shot", startFrame: 0, endFrame: n - 1, subjectIds: ["a"], cameraKeys: [], camera: { mode: "rail", cameraRail: plan.points, focalMm, aim: { ids: ["a"] }, dollyTiming: plan.dollyTiming, railFollow: defaultRailRange(n),
		craneHeight: { points: typeof plan.height === "number" ? [{ t: 0, height: plan.height }, { t: 1, height: plan.height }] : plan.height } } };
	const cams = travelTrack({ shot, frameCount: n, fps, aimAt, filmback, fovDeg: fov * 180 / Math.PI });
	return { plan, out, cams, checks: travelChecks(out, cams, { aspect, solids: {} }), centres, rail: buildRail(plan.points) };
};
// every frame: all joints in the picture at the asked size within 20 % (lowest: a tight size that holds the whole body about
// the chest it aims at is smaller, and says so), and the answer's numbers are the track's
const holds = (name, r, size = 0.41, lowest = size * 0.8) => {
	assert.equal(r.cams.length, r.out.frames.length, `${name}: the track covers every frame of the shot`);
	assert.deepEqual([r.checks.inPicture, r.checks.clipped, r.checks.behindCamera], [r.checks.frames, [], []], `${name}: ${JSON.stringify(r.checks)}`);
	assert.ok(r.checks.screenFraction[0] >= lowest && r.checks.screenFraction[1] <= size * 1.2, `${name}: ${r.checks.screenFraction}`);
	// the same fractions from the frame_shot projection (studio-agent-commands.js), camera by camera
	const fractions = r.cams.map(cam => projectSubject(r.out.frames[cam.frame].s.P.map(p => new Vector3(...p)), { position: cam.pos, yaw: cam.yaw,
		lookAt: { x: cam.pos.x - Math.sin(cam.yaw) * Math.cos(cam.pitch), y: cam.pos.y + Math.sin(cam.pitch), z: cam.pos.z - Math.cos(cam.yaw) * Math.cos(cam.pitch) } }, cam.fovDeg * Math.PI / 180, aspect).checks.screenFraction);
	assert.deepEqual(r.checks.screenFraction, [+Math.min(...fractions).toFixed(2), +Math.max(...fractions).toFixed(2)], name);
	// it ends where the subjects end: the last camera stands the planned distance from their last place
	const ends = r.centres(r.out.frames.length - 1), end = [0, 1].map(k => ends.reduce((s, p) => s + p[k], 0) / ends.length), last = r.cams.at(-1).pos;
	assert.ok(Math.abs(Math.hypot(last.x - end[0], last.z - end[1]) - r.plan.distanceM) < 0.3, `${name}: ends ${Math.hypot(last.x - end[0], last.z - end[1]).toFixed(2)} m away, planned ${r.plan.distanceM.toFixed(2)}`);
	assert.ok(r.plan.points.length >= 2, name);
};
// how unevenly the dolly moves: the largest change of the camera's step from one frame to the next (m), and its largest step
const jolt = cams => Math.max(...cams.slice(2).map((cam, i) => Math.hypot(cam.pos.x - 2 * cams[i + 1].pos.x + cams[i].pos.x, cam.pos.z - 2 * cams[i + 1].pos.z + cams[i].pos.z)));
const stride = cams => Math.max(...cams.slice(1).map((cam, i) => Math.hypot(cam.pos.x - cams[i].pos.x, cam.pos.z - cams[i].pos.z)));
// the nearest the camera comes to a subject's middle on the floor
const nearest = r => Math.min(...r.cams.map(cam => Math.min(...r.centres(cam.frame).map(([x, z]) => Math.hypot(cam.pos.x - x, cam.pos.z - z)))));

const straight = run({ n: 144, at: f => [[(6 * f) / 143, 0]] });
holds("straight", straight);
assert.equal(straight.plan.points.length, 2, "a straight walk is a straight rail");
// profile on the walker's left, as a held profile left: facing +x its left is -z, the planned distance off
assert.ok(Math.abs(straight.cams[70].pos.z + straight.plan.distanceM) < 0.1 && Math.abs(straight.cams[70].pos.x - straight.centres(70)[0][0]) < 0.1, JSON.stringify(straight.cams[70].pos));
// a walk at an even speed is a dolly at an even speed, as a rail laid by hand rides: its step changes by under 2 mm a frame
// (a step that follows the rail's 5 cm samples changes by 5 cm)
assert.ok(jolt(straight.cams) < 0.002, `an even walk rides an even dolly: its step changes by ${(jolt(straight.cams) * 1000).toFixed(1)} mm`);

const curved = run({ n: 144, at: f => { const a = (Math.PI * f) / 143; return [[4 * Math.sin(a), 4 - 4 * Math.cos(a)]]; } });
holds("curved", curved);
assert.ok(curved.plan.points.length >= 3, "a curve keeps its bend");

// speeding up to 4.5 m/s, then standing still at once for the last 40 % of the shot: the camera keeps beside the walker (along
// the travel, x); it eases over half a second either side of the stop, a quarter of that second's travel (0.56 m) at the most
const stop = run({ n: 144, at: f => { const u = f / 143; return [[u < 0.6 ? 8 * (u / 0.6) ** 2 : 8, 0]]; } });
holds("speed up and stop", stop);
const beside = Math.max(...stop.cams.map(cam => Math.abs(cam.pos.x - stop.centres(cam.frame)[0][0])));
assert.ok(beside < 0.6, `the camera keeps beside the walker as it speeds up and stops: worst ${beside.toFixed(2)} m`);

// two subjects side by side, 1.5 m apart: both stay in the picture
holds("two subjects", run({ n: 120, at: f => [[(5 * f) / 119, 0], [(5 * f) / 119, 1.5]] }));
// three in a file, the last 7 m behind the second: the rail aims at the middle of their aim points (1 m ahead of the middle
// of the ground they cover), and the distance is planned about that aim; the file's length sets the size (0.26 of the picture)
holds("an uneven file", run({ n: 120, at: f => [[(5 * f) / 119, 0], [(5 * f) / 119 - 1, 0], [(5 * f) / 119 - 8, 0]] }), 0.41, 0.2);
// a medium shot from the front three-quarter: every joint stays in the picture, the body about half its height (0.54: held about
// the chest, 0.45 m over the body's middle), not the 0.975 asked
holds("medium shot", run({ n: 120, at: f => [[(5 * f) / 119, 0]], size: 0.975, turnDeg: 40 }), 0.975, 0.5);

// a slalom, bends of 0.7 m radius 5 m from the camera: the rail follows the travel, not each bend, with no jump
const slalom = run({ n: 360, at: f => [[0.045 * f, 2.5 * Math.sin((2 * Math.PI * f) / 180)]] });
holds("slalom", slalom);
assert.ok(stride(slalom.cams) < 0.3 && nearest(slalom) > 0.8 * slalom.plan.distanceM, `a slalom: largest step ${stride(slalom.cams).toFixed(2)} m, nearest ${nearest(slalom).toFixed(2)} m`);
// out and back on one line, turning in one frame: the rail keeps the turn, the camera goes round the far end and never through
// the walker, and its step changes by under 6 cm a frame (40 cm when the turn is taken in a second)
const back = run({ n: 280, at: f => [[f <= 140 ? 0.05 * f : 0.05 * (280 - f), 0]] });
holds("out and back", back);
assert.ok(jolt(back.cams) < 0.06 && nearest(back) > 0.8 * back.plan.distanceM, `out and back: step changes by ${(jolt(back.cams) * 1000).toFixed(0)} mm, nearest ${nearest(back).toFixed(2)} m`);
// a first step that sways 8 cm aside as the walk starts from rest, seen from behind: the rail stays on the walk's line
const sway = f => (f > 48 && f < 72 ? 0.08 * Math.sin((Math.PI * (f - 48)) / 24) : 0), rest = run({ n: 240, turnDeg: 180, at: f => [[sway(f), f < 48 ? 0 : f < 72 ? (0.05 * (f - 48) ** 2) / 48 : 0.6 + 0.05 * (f - 72)]] });
holds("from rest", rest);
assert.ok(Math.max(...rest.plan.points.map(p => Math.abs(p.x))) < 0.1, `a first step's sway does not turn the rail: ${JSON.stringify(rest.plan.points)}`);
// 2 m in 20 s (0.1 m/s) at a close-up: slow travel is travel
assert.equal(run({ n: 480, at: f => [[(2 * f) / 479, 0]], size: 2.2 }).plan.travels, true, "a slow walk past what a held close-up holds gets a rail");

// a subject that sways in place lays no rail: what a held frame of that size holds is wider than where it goes
const still = run({ n: 120, at: f => [[0.1 * Math.sin(f / 10), 0]] });
assert.equal(still.plan.travels, false);
assert.ok(still.plan.extentM < still.plan.holdsM, JSON.stringify(still.plan));

// a wall 3 m off the walk on the walker's left, where a profile camera would stand behind it: the rail comes in to the near side and says so
const wall = { pos: [3, 0, -3.2], R: [[1, 0, 0], [0, 1, 0], [0, 0, 1]], half: [10, 1.5, 0.1] };
const walled = run({ n: 144, at: f => [[(6 * f) / 143, 0]], boxes: { wall } });
assert.ok(walled.plan.nearerM > 0 && walled.plan.nearerFrames, JSON.stringify(walled.plan));
assert.ok(walled.cams.every(cam => cam.pos.z > -3.1), "the camera stays on the walk's side of the wall");
assert.deepEqual([walled.checks.hidden, walled.checks.behindCamera], [[], []], JSON.stringify(walled.checks));
assert.ok(walled.checks.screenFraction[1] > 0.41 * 1.2, "nearer, the walker is larger there: the answer says what was given up");
// a wall beside 2 m of a 12 m walk: the camera comes in and goes out a metre per metre walked at the most (a step of 0.07 m
// beside the walk's 0.05), not in one frame
const short = run({ n: 240, at: f => [[0.05 * f, 0]], boxes: { wall: { ...wall, pos: [6, 0, -3.2], half: [1, 1.5, 0.1] } } });
assert.ok(short.plan.nearerM > 0 && stride(short.cams) < 0.1, `past a short wall the camera's largest step is ${stride(short.cams).toFixed(2)} m (the walk's is 0.05)`);
// a wall the camera cannot come inside of (0.5 m from the walk): it keeps its distance, and the answer says the walker is hidden
const hugged = run({ n: 144, at: f => [[(6 * f) / 143, 0]], boxes: { wall: { ...wall, pos: [3, 0, -0.6] } } });
assert.equal(hugged.plan.nearerM, 0, "a camera that no nearer place would show past the wall stays where it was asked");
assert.equal(hugged.checks.hiddenFrames, hugged.checks.sampled, JSON.stringify(hugged.checks));
console.log("PASS camera travel: straight, curved, speeding up and stopping, two subjects, an uneven file, a medium shot, a slalom, out and back, from rest, slow and along walls in the picture every frame on an even dolly; no rail in place; the answer is the track's");
