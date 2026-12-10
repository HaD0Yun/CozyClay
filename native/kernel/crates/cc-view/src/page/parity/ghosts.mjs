// The JS originals of the page lane's pure modules, run in Node on generated inputs (no browser): view-ghosts.js
// (normalizeGhostSettings, describeGhosts, ghostFrames, ghostLook, takeKeyFrames without a skill expansion),
// draft-ghost.js (draftGhostState), ghost-set.js (rideIds, takeTracks, a slot's colour), physics-overlay.js (Tubes and
// Dots instance matrices) and kernel-doc.js (sceneOps, sceneDifferences, applyDelta). Each module's functions are taken
// from its source (their other imports reach React and motion3). Prints { cases: [...] } for page/parity.rs.
// Usage: node ghosts.mjs <repo root> [seed] [n]
import { pathToFileURL } from "node:url";
import { existsSync, readFileSync } from "node:fs";
import { execFileSync } from "node:child_process";
import path from "node:path";

const root = process.argv[2];
let seed = Number(process.argv[3] ?? 11);
const N = Number(process.argv[4] ?? 300);
const THREE = await import(pathToFileURL(path.join(root, "node_modules/three/build/three.module.js")).href);
const src = (file) => readFileSync(path.join(root, "src", file), "utf8");
const between = (text, from, to) => text.slice(text.indexOf(from), to ? text.indexOf(to, text.indexOf(from)) : undefined).replace(/^export /gm, "");

const vg = src("view-ghosts.js");
const ghosts = new Function("skeletonFor", "expandUse", "motionScene", `${between(vg, "export const GHOST_MODES", "let current")}
${between(vg, "export function describeGhosts")}
return { normalizeGhostSettings, GHOST_DEFAULTS, describeGhosts, ghostFrames, ghostLook, takeKeyFrames };`)(() => null, null, null);
// draft-ghost.js left the tree with lane tr-assets: read from the commit before it
const dg = existsSync(path.join(root, "src/draft-ghost.js")) ? src("draft-ghost.js") : execFileSync("git", ["-C", root, "show", "a72278a37bfd7998d214ee06d0d7de5c106d8fbf:src/draft-ghost.js"], { encoding: "utf8" });
const draft = new Function(`${between(dg, "export const DRAFT_GHOST_COLOR", "/** \"Draft 3")} return { draftGhostState };`)();
// ghost-set.js was deleted once the kernel drew the ghosts (cc-view page/view_ghosts_draw.rs): the JS original is
// read from the commit before its deletion
const gs = existsSync(path.join(root, "src/ghost-set.js")) ? src("ghost-set.js") : execFileSync("git", ["-C", root, "show", "a72278a3:src/ghost-set.js"], { encoding: "utf8" });
const set = new Function(`${between(gs, "/** Ids of the records", "/**\n * What a record draws")} return { rideIds, takeTracks };`)();
// physics-overlay.js was deleted once the kernel viewport drew the overlay (its Tubes and Dots are page/physics_overlay.rs):
// the JS original is read from the commit before its deletion
const po = existsSync(path.join(root, "src/physics-overlay.js")) ? src("physics-overlay.js") : execFileSync("git", ["-C", root, "show", "c840880f^:src/physics-overlay.js"], { encoding: "utf8" });
const overlay = new Function("THREE", `${between(po, "const ORDER", "export class PhysicsOverlay")} return { Tubes, Dots, LINE, DOT };`)(THREE);
const kdoc = await import(pathToFileURL(path.join(root, "src/kernel/kernel-doc.js")).href);

const rand = () => ((seed = (seed * 16807) % 2147483647) / 2147483647);
const pick = (list) => list[Math.floor(rand() * list.length)];
const num = () => pick([0, 1, 2, 3, 6, 7, 24, 25, -1, 2.5, 3.5, -0.5, 1e9, NaN, Infinity, undefined, "3", null, rand() * 30 - 5]);
const r3 = () => Math.round(rand() * 1000) / 100 - 3;
const out = [];
const keep = (v) => JSON.parse(JSON.stringify(v, (k, x) => (typeof x === "number" && !Number.isFinite(x) ? String(x) : x)));

for (let i = 0; i < N; i++) {
	const patch = { mode: pick(["off", "step", "keys", "bogus", undefined]), count: num(), step: num() };
	const base = pick([ghosts.GHOST_DEFAULTS, { mode: "keys", count: 5, step: 2 }]);
	const settings = ghosts.normalizeGhostSettings(patch, base);
	out.push({ kind: "normalize", patch: keep(patch), base, out: settings, text: ghosts.describeGhosts(settings) });
	const keyFrames = Array.from({ length: Math.floor(rand() * 6) }, () => pick([rand() * 100, Math.floor(rand() * 60), -3, 0, 0.5, 47.5]));
	const args = { frame: pick([0, 12, 12.5, -4, 59, 100, NaN, rand() * 70]), last: pick([59, 0, -1, 100, NaN, 23]), mode: pick(["off", "step", "keys"]), count: pick([1, 2, 3, 6, 2.5]), step: pick([1, 4, 24, 3]), keyFrames };
	out.push({ kind: "frames", args: keep(args), out: ghosts.ghostFrames(args) });
	const side = pick(["before", "after"]), rank = pick([1, 2, 3, 6]), count = pick([1, 2, 3, 6]);
	const look = ghosts.ghostLook(side, rank, count);
	out.push({ kind: "look", side, rank, count, out: look, color: new THREE.Color().set(look.color).multiplyScalar(1.3).toArray() });
	const keysOf = () => Array.from({ length: Math.floor(rand() * 4) }, () => pick([{ f: Math.floor(rand() * 90) }, { f: rand() * 90 }, null, { f: "x" }]));
	const take = pick([null, { schema: "other" }, { schema: "cozyclay.take.v3" }, { schema: "cozyclay.take.v3", spec: { keys: keysOf(), objects: { a: { keys: keysOf() }, b: { pos: true } }, generators: [{ f0: Math.floor(rand() * 40) }, { f0: null }] } }]);
	out.push({ kind: "keys", take, out: ghosts.takeKeyFrames(take, []) });
	const now = 1e6 + Math.floor(rand() * 1e6);
	const d = pick([null, {}, { take: { schema: "cozyclay.take.v3", frameCount: pick([0, 48, 120]), fps: pick([undefined, 24, 30, 0]) }, at: pick([undefined, now - Math.floor(rand() * 2e6), now + 100]), installed: pick([undefined, true, false]), ended: pick([undefined, now - Math.floor(rand() * 2000), NaN]) }]);
	out.push({ kind: "draft", draft: keep(d), now, out: draft.draftGhostState(d, now) });
	const ids = ["a", "b", "c", "d", "e"];
	const objects = ids.map((id) => ({ id, ...(rand() < 0.5 ? { parent: pick(ids) } : {}), ...(rand() < 0.2 ? { hidden: true } : {}) }));
	const t2 = { frameCount: pick([undefined, 48]), objects: Object.fromEntries(ids.filter(() => rand() < 0.4).map((id) => [id, rand() < 0.7 ? { pos: [[0, 0, 0]], ...(rand() < 0.5 ? { frameCount: 9 } : {}) } : { rot: [1] }])) };
	out.push({ kind: "ride", objects, take: t2, out: set.rideIds(objects, t2), tracks: [...set.takeTracks(t2).entries()] });
	const points = Array.from({ length: Math.floor(rand() * 7) }, () => [r3(), r3(), r3()]);
	if (rand() < 0.2 && points.length) points.push([...points[points.length - 1]]);
	const closed = rand() < 0.5, dashed = rand() < 0.5, capacity = pick([1, 3, 64]);
	const tubes = new overlay.Tubes("#fff", capacity, overlay.LINE * 0.75);
	tubes.set(points, { closed, dashed });
	const dots = new overlay.Dots("#fff", Math.max(1, points.length), overlay.DOT);
	dots.set(points);
	out.push({ kind: "tubes", points, closed, dashed, capacity, out: Array.from(tubes.mesh.instanceMatrix.array.slice(0, tubes.mesh.count * 16)), dots: Array.from(dots.mesh.instanceMatrix.array.slice(0, dots.mesh.count * 16)) });
}
// kernel-doc.js over scenes made from a few records and their edits
const record = (id) => ({ id, x: Math.floor(rand() * 5), ...(rand() < 0.5 ? { name: pick(["a", "b"]) } : {}) });
const sceneOf = () => ({
	id: "s1",
	objects: ["o1", "o2", "o3", "o4"].filter(() => rand() < 0.8).map(record).sort(() => rand() - 0.5),
	...(rand() < 0.8 ? { stage: { characters: ["c1", "c2"].filter(() => rand() < 0.7).map(record), kernel: { k: 1 }, ...(rand() < 0.66 ? { light: pick([1, 2]) } : {}), sky: pick(["a", null]) } } : {}),
	...(rand() < 0.8 ? { shotDocument: { version: 8, frameCount: pick([360, 120]), shots: ["h1", "h2"].filter(() => rand() < 0.7).map(record), waypoints: [] } } : {}),
});
for (let i = 0; i < N; i++) {
	const page = sceneOf(), kernel = sceneOf();
	const names = rand() < 0.5 ? { pageName: pick(["p", "q"]), kernelName: pick(["p", "q", undefined]) } : {};
	const ignore = pick([[], ["light"]]);
	out.push({ kind: "doc", page, kernel, names, ignore, ops: kdoc.sceneOps(page, kernel, names), rows: kdoc.sceneDifferences(page, kernel, { ignoreStage: ignore }) });
	const doc = { name: "p", scenes: { activeSceneId: pick(["s1", "zz", undefined]), scenes: [kernel] } };
	const changes = Array.from({ length: Math.floor(rand() * 4) }, () => pick([
		{ in: "project", fields: { name: pick(["n", null]) } },
		{ in: "project", fields: { scenes: pick([null, { activeSceneId: "s2", scenes: [{ id: "s2", objects: [record("o1")] }] }]) } },
		{ in: "stage", fields: { light: pick([3, null]) } },
		{ in: "shotDocument", fields: { frameCount: pick([90, null]) } },
		{ in: pick(["objects", "characters", "shots"]), order: ["o3", "o1", "c2", "h2", "zz"] },
		{ in: pick(["objects", "characters", "shots"]), id: pick(["o1", "c1", "h1", "new"]), record: pick([null, record("new"), record("o1")]) },
	]));
	const delta = pick([{ from: 3, to: 4, changes }, { from: 2, changes }, { document: { name: "w" } }]);
	let applied;
	try { applied = { ok: kdoc.applyDelta(doc, delta, 3) }; } catch (error) { applied = { error: error.message }; }
	out.push({ kind: "delta", doc, delta, applied });
}
process.stdout.write(JSON.stringify({ cases: out }));
