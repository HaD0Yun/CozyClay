// Where the JS original places each character at each frame (root-path.js placementAt, as camera-direction.js
// createShotSubjectSampler calls it; screen-scene's to port), for the recorded documents whose cast walks a route:
// a stand-in the lane's oracle reading uses (CC_VIEW_PLACEMENTS) to check the camera anchor track before
// screen-scene lands. Prints { "<case>|<state index>": { "<character id>": [[x, y, z, rot], ...per frame] } }.
// Usage: node placements.mjs <repo root> <js output dir>
import { pathToFileURL } from "node:url";
import { readFileSync, readdirSync } from "node:fs";
import path from "node:path";

const [root, dir] = process.argv.slice(2);
const { placementAt } = await import(pathToFileURL(path.join(root, "src/root-path.js")).href);
const { shotAtFrame } = await import(pathToFileURL(path.join(root, "src/cuts.js")).href);
const out = {};
for (const name of readdirSync(dir).filter((n) => n.endsWith(".json") && !n.startsWith("log-"))) {
	const run = JSON.parse(readFileSync(path.join(dir, name), "utf8"));
	const states = [run.start, ...run.steps.map((s) => s.state)];
	let doc = null;
	states.forEach((state, i) => {
		if (state.doc !== "same") doc = state.doc;
		const scene = doc?.scene;
		const cast = scene?.stage?.characters ?? [];
		if (!cast.some((c) => c.layer?.waypoints?.length || c.placementKeys?.length)) return;
		const shots = scene.shotDocument?.shots ?? [];
		const frames = Math.max(1, scene.shotDocument?.frameCount ?? 1);
		const table = {};
		for (const c of cast) table[c.id] = Array.from({ length: frames }, (_, f) => { const p = placementAt(c, f, { shotAt: (at) => shotAtFrame(shots, at) }); return [p.x, p.y ?? 0, p.z, p.rot ?? 0]; });
		out[`${run.id}|${i}`] = table;
	});
}
process.stdout.write(JSON.stringify(out));
