// The JS original of the Top-View's view math (src/plan-navigation.js: planZoomLabel, roundZoom, planContentBounds,
// travelPoints, openingPlanView, pannedPlanView, zoomedPlanView), run in Node with its React imports removed and
// world-scale.js's WORLD given, over seeded inputs and the ends of their ranges. Prints { worldPosition, cases }.
// Usage: node plan-navigation.mjs <repo root> [seed] [count]
import { pathToFileURL } from "node:url";
import { readFileSync } from "node:fs";
import path from "node:path";

const root = process.argv[2];
const seed0 = Number(process.argv[3] ?? 7);
const count = Number(process.argv[4] ?? 400);
const { WORLD } = await import(pathToFileURL(path.join(root, "src/world-scale.js")).href);
const source = readFileSync(path.join(root, "src/plan-navigation.js"), "utf8").replace(/^import .*$/gm, "").replace(/^export /gm, "");
const api = new Function("WORLD", "HTMLInputElement", "HTMLTextAreaElement", "HTMLSelectElement",
	`${source}; return { planZoomLabel, roundZoom, planContentBounds, travelPoints, openingPlanView, pannedPlanView, zoomedPlanView, ZOOM_MIN };`)(WORLD, class {}, class {}, class {});

let s = seed0 >>> 0;
const rand = () => ((s = (Math.imul(s, 1664525) + 1013904223) >>> 0) / 4294967296);
const pick = (list) => list[Math.floor(rand() * list.length)];
const span = (a, b) => a + rand() * (b - a);
// ends of the ranges: the zoom floor and ceiling, the centre clamp, ties of the rounding
const zooms = () => pick([api.ZOOM_MIN, api.ZOOM_MIN * 0.5, 4, 5, 1, 0.1, 0.0999, 0.125, 1.005, 2.675, 0.04696969, span(0.01, 6), span(0.01, 6), NaN, Infinity]);
const coord = () => pick([0, WORLD.position, -WORLD.position, WORLD.position * 1.5, span(-30, 30), span(-300, 300)]);
const view = () => ({ x: coord(), z: coord(), zoom: zooms() });
const bounds = () => (rand() < 0.15 ? null : (() => { const a = coord(), b = coord(), c = coord(), d = coord(); return { minX: Math.min(a, b), maxX: Math.max(a, b), minZ: Math.min(c, d), maxZ: Math.max(c, d) }; })());
const nul = (v) => (Number.isFinite(v) ? v : null);

const cases = [];
const add = (kind, args, out) => cases.push({ kind, args, out });
for (let i = 0; i < count; i++) {
	const z = zooms();
	if (Number.isFinite(z) && z > 0) add("label", { zoom: z }, api.planZoomLabel(z));
	if (Number.isFinite(z)) add("round", { zoom: z }, api.roundZoom(z));
	const points = Array.from({ length: Math.floor(rand() * 5) }, () => ({ x: rand() < 0.1 ? NaN : coord(), z: coord() }));
	const boxes = Array.from({ length: Math.floor(rand() * 3) }, () => ({ x: coord(), z: coord(), ...(rand() < 0.3 ? {} : { yaw: span(-4, 4) }), width: span(0, 5), depth: span(0, 5) }));
	add("bounds", { points: points.map((p) => ({ x: nul(p.x), z: p.z })), boxes }, api.planContentBounds({ points, boxes }));
	const b = bounds(), aspect = pick([1, 16 / 9, 0.5, span(0.3, 3)]);
	if (Number.isFinite(z)) add("opening", { bounds: b, aspect, zoom: z }, api.openingPlanView(b, aspect, z));
	const v = view();
	if (Number.isFinite(v.zoom)) {
		const dx = span(-400, 400), dy = span(-400, 400), paneHeight = pick([0, 0.5, 600, span(100, 1200)]);
		add("panned", { view: v, dx, dy, paneHeight }, api.pannedPlanView(v, dx, dy, paneHeight));
		const factor = Math.pow(1.0015, -span(-800, 800)), u = span(-1, 1), w = span(-1, 1);
		add("zoomed", { view: v, factor, u, v: w, aspect }, api.zoomedPlanView(v, factor, u, w, aspect));
	}
	if (i % 20 === 0) {
		const ids = [1, 2, 3].slice(0, 1 + Math.floor(rand() * 3)), frameCount = pick([0, 1, 7, 8, 48, Math.floor(span(2, 200))]), step = pick([6, 1, 5]);
		add("travel", { ids, frameCount, step }, api.travelPoints(ids, frameCount, (id, f) => (id === 2 && f === 7 ? null : id * 1000 + f), step));
	}
}
process.stdout.write(JSON.stringify({ worldPosition: WORLD.position, cases }));
