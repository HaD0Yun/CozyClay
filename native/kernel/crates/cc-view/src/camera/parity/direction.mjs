// The JS original of the shots' follow and rail cameras (camera-direction.js buildShotCameraTracks, with
// camera-block, camera-rail-schedule, camera-rail-head, camera-hold-body), run in Node on generated shots: prints
// { cases: [...] } with each case's inputs and the JS track. aimAt and bodyAt are fixed formulas the Rust test
// repeats. Usage: node direction.mjs <repo root>
import { pathToFileURL } from "node:url";
import path from "node:path";

const root = process.argv[2];
const load = (file) => import(pathToFileURL(path.join(root, "src", file)).href);
const { buildShotCameraTracks } = await load("camera-direction.js");

let seed = 11;
const rand = () => ((seed = (seed * 1103515245 + 12345) % 2147483648) / 2147483648);
const aimAt = (id, frame) => (id === "gone" ? null : { x: id.length * 0.7 + 0.01 * frame, y: 1.1 + id.length * 0.1, z: -id.length + 0.02 * frame });
const bodyOf = (p) => [[p.x - 0.3, 0, p.z - 0.3], [p.x + 0.3, 0, p.z + 0.3], [p.x - 0.2, 1.7, p.z + 0.2], [p.x + 0.25, 1.5, p.z - 0.1]];
const cases = [];
for (let i = 0; i < 18; i += 1) {
	const frameCount = 60 + Math.floor(rand() * 80);
	let x = rand() * 2, z = rand() * 2, h = rand() * 6;
	const subjectTrack = Array.from({ length: frameCount }, (_, f) => {
		if (i % 7 === 6 && f > 20 && f < 30) return null;
		h += (i % 2 ? 0.03 : -0.02);
		x += Math.sin(h) * 0.05;
		z += Math.cos(h) * 0.05;
		return { x, y: 0.9, z, rot: 30 };
	});
	const mode = i % 3 === 0 ? "follow" : "rail";
	const cameraRail = Array.from({ length: 2 + (i % 4) }, () => ({ x: rand() * 8 - 4, z: rand() * 8 - 4 }));
	const camera = {
		mode,
		followCam: { distance: i % 3 === 0 ? 1 + rand() * 0.2 : 2 + rand() * 3, height: 1 + rand(), response: 0.4 + rand() * 0.6, lead: rand() * 0.5, railStartMode: i % 4 === 1 ? "nearest" : "head", pitchOffsetDeg: (rand() - 0.5) * 20, orbitOffsetDeg: (rand() - 0.5) * 90 },
		...(mode === "rail" ? { cameraRail } : {}),
		...(i % 5 === 1 ? { railFollow: { mode: "range", startFrame: 5, endFrame: 40 } } : {}),
		...(i % 5 === 3 ? { craneHeight: { points: [{ t: 0, height: 1.2 }, { t: 0.5, height: 2.4, yawDeg: 12, pitchDeg: -6 }, { t: 1, height: 0.9 }] } } : {}),
		...(i % 4 === 2 ? { aim: { ids: ["ab", "cde"], ...(i % 8 === 2 ? { height: 1.4 } : {}) } } : {}),
		...(i % 6 === 4 ? { aim: { point: { x: 1, y: 1.5, z: -2 } } } : {}),
		...(i % 9 === 5 ? { head: { yawDeg: 15, pitchDeg: -4 } } : {}),
		...(i % 9 === 8 ? { head: { follow: false, yawDeg: 40, pitchDeg: 10 } } : {}),
		...(i % 5 === 4 ? { focalMm: 35, rollDeg: 8 } : {}),
		...(i % 7 === 3 ? { dollyTiming: { cuts: [{ t: 0.5, d: 0.3 }], envelopes: [[1, 2, 1], [1, 0.5, 1]] } } : {}),
	};
	const startFrame = i % 3 === 2 ? 10 : 0;
	const shots = [{ id: `s${i}`, startFrame, endFrame: frameCount - 1 - (i % 2) * 5, cameraKeys: [], camera }, { id: "k", startFrame: frameCount, endFrame: frameCount + 5, cameraKeys: [], camera: { mode: "keys" } }];
	const filmback = { sensorId: i % 2 ? "super35" : "fullFrame", aspectRatio: i % 3 ? 16 / 9 : 2.39 };
	const withBodies = i % 2 === 0;
	const bodyAt = (frame) => (withBodies && subjectTrack[frame] ? bodyOf(subjectTrack[frame]) : null);
	const out = buildShotCameraTracks({ shots, subjectTrack, fps: 24, yawDegOf: () => 30, aimAt, filmback, bodyAt, fovDeg: 40 });
	cases.push({ shots, subjectTrack, filmback, withBodies, out });
}
process.stdout.write(JSON.stringify({ cases }));
