#!/usr/bin/env node
// Side by side sheets of the stage furniture for the owner (rule 0): the JS viewport's main pane (the bind corpus's
// PNG) on the left, the kernel's picture of the same show on the right (cc-viewport's viewport-picture example: the
// session's draw with the furniture slots merged, drawn by cc-gpu), with PORT-FULL.md line 4's numbers per frame.
//
//   node stage-sheet.mjs prepare <furniture corpus> <frames dir>     choose the shows, write setup.json / state.json
//   cargo run -j 2 --release -p cc-viewport --example viewport-picture -- <frames dir>
//   node stage-sheet.mjs sheet <furniture corpus> <frames dir> <sheets dir>
//
// The shows: every show where the JS draws crane marks, a route or a rail (the stage furniture beyond the ghost), and
// the rest show of the first six other documents (the shot ghost). One image per frame: JS left, kernel right.
import { existsSync, mkdirSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { readPng, writePng } from "../picture/png.mjs";

const [command, corpus, frames, sheets] = process.argv.slice(2);
if (!["prepare", "sheet"].includes(command) || !corpus || !frames || (command === "sheet" && !sheets)) {
	console.error("usage: node stage-sheet.mjs prepare <corpus> <frames> | sheet <corpus> <frames> <sheets>");
	process.exit(2);
}
const docs = readdirSync(corpus).filter((d) => /^[0-9a-f]{16}$/.test(d)).sort();
const showsOf = (d) => readdirSync(join(corpus, d)).filter((f) => f.endsWith(".json") && f !== "done.json").sort();

if (command === "prepare") {
	const chosen = [];
	let ghostOnly = 0;
	for (const d of docs) {
		for (const f of showsOf(d)) {
			const j = JSON.parse(readFileSync(join(corpus, d, f), "utf8"));
			const stage = j.draw.items.some((it) => it.layers === 32 && (it.owner?.craneIndex !== undefined || it.owner?.pathIndex !== undefined || (it.geometry?.type === "LineGeometry" && Object.keys(it.owner ?? {}).length === 0 && it.materials?.[0]?.color === "a78bfa")));
			const ghost = f === "rest.json" && ghostOnly < 6 && !stage;
			if (!stage && !ghost) continue;
			if (ghost) ghostOnly++;
			const name = `${d}-${f.replace(/\.json$/, "")}`;
			mkdirSync(join(frames, name), { recursive: true });
			writeFileSync(join(frames, name, "setup.json"), JSON.stringify(j.setup));
			writeFileSync(join(frames, name, "state.json"), JSON.stringify(j.state));
			chosen.push(name);
		}
	}
	writeFileSync(join(frames, "chosen.json"), JSON.stringify(chosen, null, 1));
	console.log(chosen.length, "frames");
} else {
	mkdirSync(sheets, { recursive: true });
	const rows = [];
	for (const name of JSON.parse(readFileSync(join(frames, "chosen.json"), "utf8"))) {
		const [d, show] = [name.slice(0, 16), name.slice(17)];
		const jsFile = join(corpus, d, `${show}.png`), kFile = join(frames, name, "kernel.png");
		if (!existsSync(jsFile) || !existsSync(kFile)) { rows.push({ name, missing: !existsSync(jsFile) ? "js" : "kernel" }); continue; }
		const a = readPng(readFileSync(jsFile)), b = readPng(readFileSync(kFile));
		const W = Math.max(a.width, b.width), H = Math.max(a.height, b.height), G = 16;
		const out = { width: W * 2 + G, height: H, rgba: new Uint8Array((W * 2 + G) * H * 4).fill(128) };
		const put = (img, x0) => { for (let y = 0; y < img.height; y++) for (let x = 0; x < img.width; x++) for (let c = 0; c < 4; c++) out.rgba[((y * out.width) + x0 + x) * 4 + c] = img.rgba[(y * img.width + x) * 4 + c]; };
		put(a, 0);
		put(b, W + G);
		writeFileSync(join(sheets, `${name}.png`), writePng(out));
		// PORT-FULL.md line 4 over the common size: per pixel the largest channel difference
		let within = 0, sum = 0, n = 0;
		if (a.width === b.width && a.height === b.height) {
			for (let i = 0; i < a.width * a.height; i++) {
				let m = 0;
				for (let c = 0; c < 3; c++) m = Math.max(m, Math.abs(a.rgba[i * 4 + c] - b.rgba[i * 4 + c]));
				if (m <= 8) within++;
				sum += m; n++;
			}
		}
		rows.push(n ? { name, within8: +(within / n * 100).toFixed(2), mean: +(sum / n).toFixed(2), pass: within / n >= 0.99 && sum / n <= 2 } : { name, size: [a.width, a.height, b.width, b.height] });
	}
	writeFileSync(join(sheets, "index.json"), JSON.stringify(rows, null, 1));
	console.log(JSON.stringify({ frames: rows.length, pass: rows.filter((r) => r.pass).length }));
}
