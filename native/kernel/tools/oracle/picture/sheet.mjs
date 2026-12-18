#!/usr/bin/env node
// Side by side sheets for the owner, who judges the looks (rule 0): the sheet frames of plan.json (extract.mjs chose
// 24 that between them show the most features), the JS original's picture alone, or beside a port's.
//   node sheet.mjs --corpus <dir> --js <js run> --out <dir> [--port <port run> --label <word>]
// Without --port: <out>/<NN>-<doc>-<finish>-f<frame>.png, the JS frame as it is.
// With --port: the same names, the JS frame on the left and the port's on the right, each at half size, a 16 px
// gutter between; a missing port frame is left grey. Writes <out>/index.json (which file is which frame).
import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { readPng, shrink, writePng } from "./png.mjs";

const opt = {};
for (let i = 2; i < process.argv.length; i += 2) opt[process.argv[i].replace(/^--/, "")] = process.argv[i + 1];
if (!opt.corpus || !opt.js || !opt.out) { console.error("usage: node sheet.mjs --corpus <dir> --js <js run> --out <dir> [--port <port run> --label <word>]"); process.exit(2); }
const plan = JSON.parse(readFileSync(join(resolve(opt.corpus), "plan.json"), "utf8"));
mkdirSync(resolve(opt.out), { recursive: true });
const index = [];
plan.sheet.forEach((s, i) => {
	const rel = join(s.id, `${s.finish}-f${s.frame}.png`), name = `${String(i + 1).padStart(2, "0")}-${s.id}-${s.finish}-f${s.frame}.png`;
	const jsFile = join(resolve(opt.js), rel);
	if (!existsSync(jsFile)) { index.push({ name, frame: rel, missing: "js" }); return; }
	if (!opt.port) { writeFileSync(join(resolve(opt.out), name), readFileSync(jsFile)); index.push({ name, frame: rel, look: s.look }); return; }
	const a = readPng(readFileSync(jsFile)), W = Math.round(a.width / 2), H = Math.round(a.height / 2), G = 16;
	const portFile = join(resolve(opt.port), rel), b = existsSync(portFile) ? readPng(readFileSync(portFile)) : null;
	const out = { width: W * 2 + G, height: H, rgba: new Uint8Array((W * 2 + G) * H * 4).fill(128) };
	const put = (img, x0) => { const s2 = shrink(img, W, H); for (let y = 0; y < H; y++) out.rgba.set(s2.rgba.subarray(y * W * 4, (y + 1) * W * 4), (y * out.width + x0) * 4); };
	put(a, 0); if (b) put(b, W + G);
	writeFileSync(join(resolve(opt.out), name), writePng(out));
	index.push({ name, frame: rel, look: s.look, left: "js", right: opt.label ?? "port", portMissing: !b });
});
writeFileSync(join(resolve(opt.out), "index.json"), JSON.stringify(index, null, "\t"));
console.log(JSON.stringify({ sheets: index.length, missing: index.filter((x) => x.missing || x.portMissing).length, out: resolve(opt.out) }));
