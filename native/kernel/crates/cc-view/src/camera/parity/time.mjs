// Times of the JS original on fixed inputs, for the Rust port's times beside them (camera/parity.rs, ignored test
// `times_beside_the_js`): a 2,400-frame walk through buildFollowTrack and buildRailFollowTrack (a rail of 6 control
// points), and 20,000 N-key camera samples (cameraMoveAt). Each is run 20 times after 3 warm-up runs; prints the
// inputs and the median milliseconds. Usage: node time.mjs <repo root>
import { pathToFileURL } from "node:url";
import path from "node:path";

const root = process.argv[2];
const load = (file) => import(pathToFileURL(path.join(root, "src", file)).href);
const follow = await load("camera-follow.js");
const move = await load("camera-move.js");
const subject = Array.from({ length: 2400 }, (_, f) => ({ x: Math.sin(f / 200) * 6, z: f / 100 + Math.sin(f / 37) * 0.3 }));
const control = [{ x: -5, z: -3 }, { x: -2, z: 4 }, { x: 1, z: 2 }, { x: 4, z: 8 }, { x: 6, z: 12 }, { x: 2, z: 20 }];
const keys = Array.from({ length: 5 }, (_, k) => ({ frame: k * 500, framing: { pos: { x: k, y: 1.5 + k * 0.1, z: -k }, yaw: k * 0.4, pitch: -0.1 * k, fovDeg: 30 + k * 5 } }));
const median = (fn) => {
	for (let i = 0; i < 3; i += 1) fn();
	const times = [];
	for (let i = 0; i < 20; i += 1) { const t = performance.now(); fn(); times.push(performance.now() - t); }
	return times.sort((a, b) => a - b)[10];
};
const rail = follow.buildRail(control);
const out = {
	subject, control, keys,
	ms: {
		follow: median(() => follow.buildFollowTrack(subject, 24, {})),
		rail: median(() => follow.buildRailFollowTrack(subject, 24, rail, {})),
		moves: median(() => { for (let f = 0; f < 20000; f += 1) move.cameraMoveAt(keys, { x: 0, z: 0 }, f / 10, {}); }),
	},
};
process.stdout.write(JSON.stringify(out));
