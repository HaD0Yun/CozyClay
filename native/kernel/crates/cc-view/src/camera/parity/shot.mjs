// The JS original of the shot camera's math (camera-move.js cameraMoveAt over N keys and eases, shot.js deriveShot,
// slateLine, the lens conversions, rail-aim-feel.js), run in Node on generated inputs. Prints { moves, derived,
// aims }. The anchor function is a fixed formula the Rust test repeats. Usage: node shot.mjs <repo root>
import { pathToFileURL } from "node:url";
import path from "node:path";
import { existsSync } from "node:fs";

const root = process.argv[2];
const load = (file) => import(pathToFileURL(path.join(root, "src", file)).href);
// camera-move.js was deleted once the page called the Rust (lane tr-camera): its moves are then not compared
const move = existsSync(path.join(root, "src/camera-move.js")) ? await load("camera-move.js") : null;
const shot = await load("shot.js");
const feel = await load("rail-aim-feel.js");

let seed = 5;
const rand = () => ((seed = (seed * 1103515245 + 12345) % 2147483648) / 2147483648);
const anchorAt = (f) => ({ x: Math.sin(f / 30) * 2, z: f / 50 });
const eases = [undefined, "linear", "easeIn", "easeOut", "easeInOut", "bogus"];
const sensors = ["fullFrame", "super35", "super16", "65mm", undefined, "nope"];
const moves = [];
for (let i = 0; i < 40; i += 1) {
	const count = 1 + (i % 5);
	let frame = Math.floor(rand() * 10);
	const keys = Array.from({ length: count }, (_, k) => {
		frame += 5 + Math.floor(rand() * 40);
		const pitch = i % 13 === 7 && k === 1 ? Math.PI / 2 : (rand() - 0.5) * 1.2;
		return { frame, ease: eases[(i + k) % eases.length], framing: { pos: { x: rand() * 8 - 4, y: 0.3 + rand() * 3, z: rand() * 8 - 4 }, yaw: (rand() - 0.5) * 7, pitch, fovDeg: 20 + rand() * 60, ...(k % 2 ? { rollDeg: (rand() - 0.5) * 30 } : {}) } };
	});
	const filmback = { sensorId: sensors[i % sensors.length], aspectRatio: [16 / 9, 2.39, 1, 9 / 16, undefined][i % 5] };
	const frames = [keys[0].frame - 3, ...keys.flatMap((k) => [k.frame, k.frame + 2.5, k.frame + 7]), keys.at(-1).frame + 50];
	const fixed = i % 2 === 0;
	if (!move) continue;
	const out = frames.map((f) => move.cameraMoveAt(keys, fixed ? { x: 1, z: -2 } : anchorAt, f, filmback));
	moves.push({ keys, filmback, frames, fixed, out });
}
const derived = [];
for (let i = 0; i < 60; i += 1) {
	const cam = { x: rand() * 10 - 5, y: rand() * 4, z: rand() * 10 - 5 };
	const subject = { x: rand() * 2 - 1, z: rand() * 2 - 1, rot: rand() * 360 - 180 };
	const fovRad = (10 + rand() * 80) * Math.PI / 180;
	const filmback = { sensorId: sensors[i % sensors.length], aspectRatio: [16 / 9, 2.39, 1, 9 / 16, undefined][i % 5] };
	const height = i % 3 ? 1.8 : 0.9 + rand();
	const d = shot.deriveShot(cam, subject, fovRad, height, filmback);
	derived.push({ cam, subject, fovRad, filmback, height, out: d, slate: shot.slateLine(d) });
}
const aims = Array.from({ length: 20 }, (_, i) => {
	const stored = i % 4 === 0 ? null : { sensitivity: rand() * 50, smoothing: i % 3 ? rand() * 1.4 : "x" };
	const f = feel.readRailAimFeel({ getItem: () => JSON.stringify(stored) });
	const shown = { yaw: rand(), pitch: rand() - 0.5 }, target = { yaw: rand() * 2, pitch: rand() - 0.5 }, seconds = rand() * 0.1;
	return { stored, feel: f, perPixel: feel.aimRadiansPerPixel(f), shown, target, seconds, smoothed: feel.smoothAim(shown, target, seconds, f.smoothing) };
});
process.stdout.write(JSON.stringify({ moves, derived, aims }));
