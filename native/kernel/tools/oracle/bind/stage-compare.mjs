#!/usr/bin/env node
// The stage furniture's measure (lane bind-furniture-stage): the JS viewport's draw of every recorded show of the
// bind corpus against what cc-view's stage furniture slots draw for the session the recorded state shows
// (furniture/stage_oracle.rs writes them), kind by kind, item by item, by PORT-FULL.md line 1 (numbers within
// 1e-5 relative, strings, booleans, null and key sets exactly).
//
// The JS draw marks some furniture nodes with an owner (page.js OWNER_KEYS) and leaves others unmarked; the measure
// gives each JS item to a kind by the mount order App.jsx keeps (rail preview, route handles, crane rings and
// marks, ..., shot ghost), never by a scene:
//   shotGhost     items marked shotCameraPick, and the LineSegments right after the last of them (its frustum)
//   craneMarks    items marked craneIndex or craneRing, and the unmarked GIZMO_LAYER items between the first and the
//                 last of them
//   routeHandles  items marked pathIndex or pathRing, and before the first of them the unmarked GIZMO_LAYER items back
//                 to and with the nearest LineGeometry (the route's own line opens the group)
//   railHandles   unmarked GIZMO_LAYER LineGeometry items right before the route group, else right before the crane
//                 marks, else right before the shot ghost, else (look-through) every unmarked GIZMO_LAYER
//                 LineGeometry item; lines drawn without a depth test (the measure tool's, mounted before the ghost) are
//                 not the rail's
//   planBoard     every item on PLAN_LAYER alone (layers mask 4)
// and the inset (shot_inset.rs): the inset pane, whether it is drawn and with which camera, against the setup's.
// A show counts for a kind when either side draws it; it is the same when both lists are the same.
//
//   node stage-compare.mjs <corpus furniture dir> <rust out dir> [--report file.json] [--examples 3]
import { readdirSync, readFileSync, writeFileSync, existsSync } from "node:fs";
import { join } from "node:path";

const argv = process.argv.slice(2);
const opt = (name, fallback) => { const i = argv.indexOf(name); return i >= 0 ? argv[i + 1] : fallback; };
const [corpus, rust] = argv.filter((a, i) => !a.startsWith("--") && !(i > 0 && argv[i - 1].startsWith("--")));
const reportFile = opt("--report", null), examples = Number(opt("--examples", 3)), tol = 1e-5;
if (!corpus || !rust) { console.error("usage: node stage-compare.mjs <corpus> <rust out> [--report f]"); process.exit(2); }

function diff(x, y, path = "") {
	if (typeof x === "number" && typeof y === "number") {
		if (Number.isNaN(x) || Number.isNaN(y)) return Number.isNaN(x) && Number.isNaN(y) ? null : { path, a: x, b: y };
		if (!Number.isFinite(x) || !Number.isFinite(y)) return x === y ? null : { path, a: x, b: y };
		return Math.abs(x - y) <= tol * Math.max(1, Math.abs(x), Math.abs(y)) ? null : { path, a: x, b: y };
	}
	if (x === null || y === null || typeof x !== "object" || typeof y !== "object") return x === y ? null : { path, a: x, b: y };
	if (Array.isArray(x) !== Array.isArray(y)) return { path, a: "array/object", b: "object/array" };
	if (Array.isArray(x)) {
		if (x.length !== y.length) return { path: `${path}.length`, a: x.length, b: y.length };
		for (let i = 0; i < x.length; i++) { const d = diff(x[i], y[i], `${path}[${i}]`); if (d) return d; }
		return null;
	}
	const kx = Object.keys(x).filter((k) => x[k] !== undefined).sort(), ky = Object.keys(y).filter((k) => y[k] !== undefined).sort();
	if (kx.join("\0") !== ky.join("\0")) return { path: `${path}{keys}`, a: kx.filter((k) => !ky.includes(k)), b: ky.filter((k) => !kx.includes(k)) };
	for (const k of kx) { const d = diff(x[k], y[k], `${path}.${k}`); if (d) return d; }
	return null;
}

const has = (it, keys) => keys.some((k) => it.owner?.[k] !== undefined);
const unmarked = (it) => Object.keys(it.owner ?? {}).length === 0;
const gizmo = (it) => it.layers === 32;
const isLine2 = (it) => it.geometry?.type === "LineGeometry";
// the measure tool (mounted between the crane marks and the ghost) draws its line over everything (depthTest false)
const depthLine2 = (it) => isLine2(it) && it.materials?.[0]?.depthTest !== false;

/** The JS draw's items of each kind (indices into draw.items). */
export function jsKinds(items) {
	const out = { shotGhost: [], craneMarks: [], routeHandles: [], railHandles: [], planBoard: [] };
	items.forEach((it, i) => { if (it.layers === 4) out.planBoard.push(i); });
	const ghost = items.flatMap((it, i) => (has(it, ["shotCameraPick"]) ? [i] : []));
	if (ghost.length) { const last = ghost.at(-1); if (items[last + 1]?.kind === "LineSegments" && unmarked(items[last + 1]) && gizmo(items[last + 1])) ghost.push(last + 1); }
	out.shotGhost = ghost;
	const crane = items.flatMap((it, i) => (has(it, ["craneIndex", "craneRing"]) ? [i] : []));
	if (crane.length) for (let i = crane[0]; i <= crane.at(-1); i++) if (!crane.includes(i) && unmarked(items[i]) && gizmo(items[i])) crane.push(i);
	out.craneMarks = crane.sort((a, b) => a - b);
	const route = items.flatMap((it, i) => (has(it, ["pathIndex", "pathRing"]) ? [i] : []));
	let routeStart = null;
	if (route.length) {
		const first = route[0];
		for (let i = first - 1; i >= 0 && unmarked(items[i]) && gizmo(items[i]); i--) { route.push(i); if (isLine2(items[i])) { routeStart = i; break; } }
		for (let i = first; i <= Math.max(...route); i++) if (!route.includes(i) && unmarked(items[i]) && gizmo(items[i])) route.push(i);
	}
	out.routeHandles = route.sort((a, b) => a - b);
	const before = routeStart ?? (crane.length ? crane[0] : ghost.length ? ghost[0] : null);
	if (before != null) { for (let i = before - 1; i >= 0 && unmarked(items[i]) && gizmo(items[i]) && depthLine2(items[i]); i--) out.railHandles.unshift(i); }
	else items.forEach((it, i) => { if (unmarked(it) && gizmo(it) && depthLine2(it)) out.railHandles.push(i); });
	return out;
}

const KINDS = ["shotGhost", "craneMarks", "routeHandles", "railHandles", "planBoard"];
// A drei <Text> (troika) lays its glyphs out with the font file: the port draws its lettering from the bundled typeface
// (PORT-BIND policy: a browser's fonts), so the laid-out box is left out of the comparison and counted apart.
const troika = (it) => (it.geometry?.attributes ?? []).includes("aTroikaGlyphBounds");
let textItems = 0;
// A material whose depthTest the JS holds as the number 0 is one React reset when the JSX stopped passing the prop (a
// selected footprint's material reused unselected): the JSX declares none there, so the port keeps the default (true);
// counted apart (listed: a JS behaviour the port does not keep).
let resetDepthTest = 0;
const unreset = (it, js) => (it.materials?.some((m) => m?.depthTest === 0) ? (js && resetDepthTest++, { ...it, materials: it.materials.map((m) => (m?.depthTest === 0 ? { ...m, depthTest: true } : m)) }) : it);
const strip = (raw, js = false) => { const it = unreset(raw, js); return troika(it) ? (js && textItems++, { ...it, geometry: { ...it.geometry, box: null } }) : it; };
const count = {}, kindsOfDiff = {}, ex = [];
for (const k of KINDS) count[k] = { shows: 0, same: 0, different: 0, jsOnly: 0, rustOnly: 0, items: 0 };
let shows = 0, rustMs = 0;
const inset = { lookThrough: { shows: 0, same: 0, different: 0 }, other: { shows: 0, same: 0, different: 0 } };
for (const doc of readdirSync(corpus).filter((d) => /^[0-9a-f]{16}$/.test(d)).sort()) {
	for (const f of readdirSync(join(corpus, doc)).filter((f) => f.endsWith(".json") && f !== "done.json").sort()) {
		const js = JSON.parse(readFileSync(join(corpus, doc, f), "utf8"));
		const rf = join(rust, doc, f);
		const rs = existsSync(rf) ? JSON.parse(readFileSync(rf, "utf8")) : {};
		shows++; rustMs += rs.ms ?? 0;
		const jk = jsKinds(js.draw.items);
		{
			const p = js.setup.insetPane ?? [0, 0, 0, 0], shown = p[2] >= 2 && p[3] >= 2;
			const d = diff({ insetPane: p, shown, camera: shown ? "plan" : "none" }, rs.inset ?? null);
			const c = js.show === "look-through" ? inset.lookThrough : inset.other;
			c.shows++; if (d) c.different++; else c.same++;
		}
		for (const k of KINDS) {
			const a = jk[k].map((i) => strip(js.draw.items[i], true)), b = (rs[k] ?? []).map((it) => strip(it));
			if (!a.length && !b.length) continue;
			const c = count[k]; c.shows++; c.items += a.length;
			if (!b.length) { c.jsOnly++; c.different++; (kindsOfDiff[`${k}: not drawn`] ??= 0); kindsOfDiff[`${k}: not drawn`]++; continue; }
			if (!a.length) { c.rustOnly++; c.different++; (kindsOfDiff[`${k}: drawn where the JS draws none`] ??= 0); kindsOfDiff[`${k}: drawn where the JS draws none`]++; continue; }
			const d = diff(a, b);
			if (!d) { c.same++; continue; }
			c.different++;
			const key = `${k}: ${d.path.replace(/\[\d+\]/g, "[]")}`;
			kindsOfDiff[key] = (kindsOfDiff[key] ?? 0) + 1;
			if (ex.filter((e) => e.key === key).length < examples) ex.push({ key, doc, show: f, path: d.path, js: d.a, rust: d.b });
		}
	}
}
const report = { shows, rustMs: Math.round(rustMs), textItemsBoxLeftOut: textItems, depthTestResetItems: resetDepthTest, count, inset, kindsOfDiff, examples: ex };
console.log(JSON.stringify({ shows, rustMs: report.rustMs, textItemsBoxLeftOut: textItems, depthTestResetItems: resetDepthTest, count, inset, kindsOfDiff }, null, 1));
if (reportFile) writeFileSync(reportFile, JSON.stringify(report, null, 1));
