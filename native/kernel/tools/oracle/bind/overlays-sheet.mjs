#!/usr/bin/env node
// The overlays' pictures (lane page-overlays): for every show painted by overlays-list --paint, a sheet frame with the
// JS viewport's main pane (overlays-record.mjs) on the left and the kernel session's paint on the right, each at half
// size; and the picture measure per frame: the mean absolute RGB difference (0..255) of the two at the JS frame's size
// (the kernel frame is drawn at the same pane size), and the same for the doc's `rest` show, so what an overlay adds is
// read apart from the scene's own differences. No look is judged here (rule 0).
//   node overlays-sheet.mjs <js dir> <kernel dir> <sheet dir> [--report file.json]
import { existsSync, mkdirSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { readPng, shrink, writePng } from "../picture/png.mjs";

const [jsDir, rsDir, out] = process.argv.slice(2);
const report = process.argv.includes("--report") ? process.argv[process.argv.indexOf("--report") + 1] : null;
mkdirSync(out, { recursive: true });
const mad = (a, b) => {
	if (a.width !== b.width || a.height !== b.height) b = shrink(b, a.width, a.height);
	let s = 0;
	for (let i = 0; i < a.rgba.length; i += 4) s += Math.abs(a.rgba[i] - b.rgba[i]) + Math.abs(a.rgba[i + 1] - b.rgba[i + 1]) + Math.abs(a.rgba[i + 2] - b.rgba[i + 2]);
	return s / (a.width * a.height * 3);
};
const rows = [];
for (const doc of readdirSync(rsDir).sort()) {
	for (const name of readdirSync(join(rsDir, doc)).filter((n) => n.endsWith(".png")).sort()) {
		const jf = join(jsDir, doc, name), rf = join(rsDir, doc, name);
		if (!existsSync(jf)) continue;
		const a = readPng(readFileSync(jf)), b = readPng(readFileSync(rf));
		const W = Math.round(a.width / 2), H = Math.round(a.height / 2), G = 16;
		const img = { width: W * 2 + G, height: H, rgba: new Uint8Array((W * 2 + G) * H * 4).fill(128) };
		const put = (p, x0) => { const s2 = shrink(p, W, H); for (let y = 0; y < H; y++) img.rgba.set(s2.rgba.subarray(y * W * 4, (y + 1) * W * 4), (y * img.width + x0) * 4); };
		put(a, 0); put(b, W + G);
		writeFileSync(join(out, `${doc}--${name}`), writePng(img));
		rows.push({ doc, show: name.replace(/\.png$/, ""), mad: +mad(a, b).toFixed(3) });
	}
}
const byShow = {};
for (const r of rows) (byShow[r.show] ??= []).push(r.mad);
const rest = Object.fromEntries(rows.filter((r) => r.show === "rest").map((r) => [r.doc, r.mad]));
const summary = Object.fromEntries(Object.entries(byShow).map(([k, v]) => [k, { frames: v.length, meanMad: +(v.reduce((x, y) => x + y, 0) / v.length).toFixed(3), maxMad: Math.max(...v) }]));
const overRest = rows.filter((r) => r.show !== "rest" && rest[r.doc] !== undefined).map((r) => r.mad - rest[r.doc]);
console.log(JSON.stringify({ frames: rows.length, summary, overRest: overRest.length ? { n: overRest.length, mean: +(overRest.reduce((x, y) => x + y, 0) / overRest.length).toFixed(3), max: +Math.max(...overRest).toFixed(3) } : null }, null, 1));
if (report) writeFileSync(report, JSON.stringify({ rows, summary }, null, 1));
