#!/usr/bin/env node
// Lane bind-playback's measure (PORT-BIND.md): the frame and look-through shows of the bind corpus, each reached by the
// kernel viewport from its document's rest show through the page's entry points (view.tick to the show's frame,
// view.mode look-through with the page's layout), against the JS page's recorded show.
//
//   node playback-compare.mjs <furniture corpus> <answers dir> [--run] [--report file.json]
//
// --run first writes the answers with the kernel (cargo test -p cc-view, test `measure_shows` of
// page/slots/playback.rs, which opens each show's rest state with view.open and calls the entry points).
//
// Compared, by PORT-FULL.md lines 1 and 6 (numbers within 1e-5 relative, strings and keys exactly):
//   state   cameras.editor, cameras.active, cameras.shot (without aspect and projection while the editor view is shown:
//           the JS does not repeat them, compare.mjs), frame, lookThroughShot
//   items   the draw's document items in order (an item whose owner marks name a scene object or a cast member and
//           nothing else): owner, kind, name and world matrix
//   export  the draw's exportCamera (the shot camera and filmback of the frame)
// A show is the same when all three are. Prints the counts, and per part the kinds of differences.
import { readdirSync, readFileSync, writeFileSync, existsSync } from "node:fs";
import { join, dirname, resolve } from "node:path";
import { spawnSync } from "node:child_process";
import { fileURLToPath, pathToFileURL } from "node:url";

const isMain = process.argv[1] && import.meta.url === pathToFileURL(resolve(process.argv[1])).href;
const argv = isMain ? process.argv.slice(2) : [];
const opt = (name, fallback) => { const i = argv.indexOf(name); return i >= 0 ? argv[i + 1] : fallback; };
const [corpus, answers] = argv.filter((x, i) => !x.startsWith("--") && !(i > 0 && argv[i - 1].startsWith("--") && argv[i - 1] !== "--run"));
const reportFile = opt("--report", null), tol = Number(opt("--tol", 1e-5));
if (isMain && (!corpus || !answers)) { console.error("usage: node playback-compare.mjs <furniture corpus> <answers dir> [--run] [--report f]"); process.exit(2); }
const kernel = resolve(dirname(fileURLToPath(import.meta.url)), "../../..");

if (isMain && argv.includes("--run")) {
	const t0 = Date.now();
	const r = spawnSync("cargo", ["test", "-j", "2", "--release", "-p", "cc-view", "--lib", "page::slots::playback::tests::measure_shows", "--", "--nocapture"], {
		cwd: kernel, env: { ...process.env, CC_BIND_FURNITURE: resolve(corpus), CC_BIND_OUT: resolve(answers) }, encoding: "utf8", maxBuffer: 1 << 26,
	});
	const line = (r.stdout ?? "").split("\n").find((l) => l.startsWith("{\"docs\""));
	if (r.status !== 0 || !line) { console.error(r.stderr?.slice(-4000)); process.exit(1); }
	console.log("kernel run", line, "wall ms", Date.now() - t0);
}

export function diff(x, y, path = "", t = tol) {
	if (typeof x === "number" && typeof y === "number") {
		if (Number.isNaN(x) || Number.isNaN(y)) return Number.isNaN(x) && Number.isNaN(y) ? null : { path, a: x, b: y };
		if (!Number.isFinite(x) || !Number.isFinite(y)) return x === y ? null : { path, a: x, b: y };
		return Math.abs(x - y) <= t * Math.max(1, Math.abs(x), Math.abs(y)) ? null : { path, a: x, b: y };
	}
	if (x === null || y === null || typeof x !== "object" || typeof y !== "object") return x === y ? null : { path, a: x, b: y };
	if (Array.isArray(x) !== Array.isArray(y)) return { path, a: "array/object", b: "object/array" };
	if (Array.isArray(x)) {
		if (x.length !== y.length) return { path: `${path}.length`, a: x.length, b: y.length };
		for (let i = 0; i < x.length; i++) { const d = diff(x[i], y[i], `${path}[${i}]`, t); if (d) return d; }
		return null;
	}
	const kx = Object.keys(x).filter((k) => x[k] !== undefined).sort(), ky = Object.keys(y).filter((k) => y[k] !== undefined).sort();
	if (kx.join("\u0000") !== ky.join("\u0000")) return { path: `${path}{keys}`, a: kx.filter((k) => !ky.includes(k)), b: ky.filter((k) => !kx.includes(k)) };
	for (const k of kx) { const d = diff(x[k], y[k], `${path}.${k}`, t); if (d) return d; }
	return null;
}

const DOC_MARKS = new Set(["sceneObjectId", "characterPick"]);
const isDocItem = (it) => { const k = Object.keys(it.owner ?? {}); return k.length > 0 && k.every((m) => DOC_MARKS.has(m)); };
const items = (draw) => (draw?.items ?? []).filter(isDocItem).map((it) => ({ owner: it.owner, kind: it.kind, name: it.name, world: it.world }));
function statePart(state) {
	const cams = state?.cameras ?? {};
	const shot = cams.shot && !state.lookThroughShot ? (({ aspect, projection, ...rest }) => rest)(cams.shot) : cams.shot;
	return { editor: cams.editor, active: cams.active, shot, frame: state?.frame, lookThroughShot: state?.lookThroughShot };
}
// the kind of a difference: its path with indices and numbers folded
const kindOf = (part, d) => `${part}:${d.path.replace(/\[\d+\]/g, "[]").replace(/^\./, "")}`;

if (isMain) {
const rows = [], kinds = {};
let shows = 0, same = 0, refused = 0, missing = 0;
const parts = { state: 0, items: 0, export: 0 };
for (const doc of readdirSync(corpus).sort()) {
	if (!existsSync(join(corpus, doc, "rest.json"))) continue;
	for (const name of readdirSync(join(corpus, doc)).sort()) {
		if (!(name.startsWith("frame_") || name === "look-through.json") || !name.endsWith(".json")) continue;
		shows++;
		const want = JSON.parse(readFileSync(join(corpus, doc, name), "utf8"));
		const file = join(answers, doc, name);
		if (!existsSync(file)) { missing++; rows.push({ doc, show: want.show, missing: true }); continue; }
		const got = JSON.parse(readFileSync(file, "utf8"));
		if (got.refused) { refused++; rows.push({ doc, show: want.show, refused: got.refused }); kinds["refused"] = (kinds["refused"] ?? 0) + 1; continue; }
		const ds = {
			state: diff(statePart(want.state), statePart(got.state)),
			items: diff(items(want.draw), items(got.draw)),
			export: diff(want.draw?.exportCamera ?? null, got.draw?.exportCamera ?? null),
		};
		let all = true;
		for (const [p, d] of Object.entries(ds)) {
			if (!d) { parts[p]++; continue; }
			all = false;
			const k = kindOf(p, d);
			kinds[k] = (kinds[k] ?? 0) + 1;
		}
		if (all) same++;
		rows.push({ doc, show: want.show, same: all, diffs: Object.fromEntries(Object.entries(ds).filter(([, d]) => d)) });
	}
}
const summary = { shows, same, different: shows - same - refused - missing, refused, missing, samePerPart: parts, kinds };
console.log(JSON.stringify(summary, null, 1));
if (reportFile) writeFileSync(reportFile, JSON.stringify({ summary, rows }, null, 1));
}
