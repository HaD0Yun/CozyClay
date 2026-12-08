// The JS original of the follow and rail cameras, run in Node on generated inputs: prints { cases: [...] } with each
// case's inputs and the JS outputs, for the Rust parity test (camera/parity.rs). No dependency: the modules are pure.
// Usage: node follow.mjs <repo root>
import { pathToFileURL } from "node:url";
import path from "node:path";

const root = process.argv[2];
const load = (file) => import(pathToFileURL(path.join(root, "src", file)).href);
const follow = await load("camera-follow.js");
const envelope = await load("speed-envelope.js");

// a seeded generator, so every run makes the same inputs
let seed = 7;
const rand = () => ((seed = (seed * 1103515245 + 12345) % 2147483648) / 2147483648);
const walk = (kind, frames) => {
	const out = [];
	let x = rand() * 4 - 2, z = rand() * 4 - 2, heading = rand() * Math.PI * 2;
	for (let f = 0; f < frames; f += 1) {
		const speed = kind === "still" ? 0 : kind === "stopgo" ? (Math.floor(f / 20) % 2 ? 0 : 1.4) : kind === "run" ? 4.5 : 1.3;
		if (kind === "corner" && f === Math.floor(frames / 2)) heading += Math.PI / 2;
		if (kind === "circle") heading += 0.04;
		x += Math.sin(heading) * speed / 24;
		z += Math.cos(heading) * speed / 24;
		out.push({ x, z, y: 1 + 0.3 * Math.sin(f / 9) });
	}
	return out;
};
const cases = [];
const kinds = ["straight", "corner", "stopgo", "circle", "still", "run"];
for (let i = 0; i < 24; i += 1) {
	const kind = kinds[i % kinds.length];
	const frames = 30 + Math.floor(rand() * 90);
	const subject = walk(kind, frames);
	const fps = [24, 30, 12][i % 3];
	const params = {
		distance: 1.5 + rand() * 4, height: 0.8 + rand() * 2, response: 0.3 + rand(), lead: rand() * 0.6,
		pitchOffsetDeg: (rand() - 0.5) * 30, orbitOffsetDeg: (rand() - 0.5) * 200,
		...(i % 4 === 1 ? { lensHalfTan: Math.tan(0.4) * 16 / 9 } : {}),
		...(i % 5 === 2 ? { initialDir: { x: rand() - 0.5, z: rand() - 0.5 } } : {}),
	};
	cases.push({ fn: "buildFollowTrack", subject, fps, params, out: follow.buildFollowTrack(subject, fps, params) });
	const control = Array.from({ length: 2 + (i % 5) }, () => ({ x: rand() * 10 - 5, z: rand() * 10 - 5 }));
	const rail = follow.buildRail(control);
	const timing = i % 3 === 0 ? envelope.createTiming({ cuts: [{ t: 0.4, d: 0.25 }], envelopes: [[0.2, 1, 2, 1], [1, 3, 0.5]] }) : null;
	const crane = i % 2 === 0 ? { points: [{ t: 0, height: 1 }, { t: 0.3, height: 2.5 }, { t: 0.7, height: 0.6 }, { t: 1, height: 1.8 }] } : null;
	const railParams = { ...params, ...(timing ? { dollyTiming: timing } : {}), ...(crane ? { craneHeight: crane } : {}),
		...(i % 4 === 3 ? { railStartMode: "nearest" } : {}), ...(i % 6 === 5 ? { aimPerFrame: true, distanceInfluence: 0 } : {}) };
	cases.push({ fn: "buildRailFollowTrack", subject, fps, control, timingInput: timing ? { cuts: [{ t: 0.4, d: 0.25 }], envelopes: [[0.2, 1, 2, 1], [1, 3, 0.5]] } : null,
		params: railParams, rail, out: follow.buildRailFollowTrack(subject, fps, rail, railParams) });
	const stroke = Array.from({ length: 40 }, (_, k) => ({ x: k * 0.1 + (rand() - 0.5) * 0.2, z: Math.sin(k / 6) + (rand() - 0.5) * 0.2 }));
	cases.push({ fn: "simplifyStroke", stroke, out: follow.simplifyStroke(stroke) });
}
process.stdout.write(JSON.stringify({ cases }));
