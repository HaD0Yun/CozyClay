#!/usr/bin/env node
// The viewport's pictures: the three.js viewport of this tree against the kernel's (cc-viewport), on the picture
// group's 24 sheet frames (plan.json `sheet`), by the picture group's measure (PORT-FULL.md pass line 4).
//
//   node viewport-sheet.mjs capture <picture corpus> <out> [--port 5671] [--cdp 5672] [--only <id>] [--finish off]
//     Opens each sheet document in the Studio (this tree's dev server on --port; run it with COZYCLAY_KERNEL_VIEW=1
//     for the kernel canvas), puts the playhead on the sheet frame, and writes <out>/<nn>-<id>/: setup.json and
//     state.json (the screen oracle's page.js SETUP and STATE), three.png (the main pane of the three.js canvas, every
//     other element hidden) and, when the page has the switch on, page-kernel.png (the kernel's canvas, drawn by
//     cc-gpu on the page's WebGPU device, the session opened on that same setup and state) and page-kernel.json.
//   cargo run -j 2 --release -p cc-viewport --example viewport-picture -- <out>
//     writes <out>/<nn>-<id>/kernel.png natively (Metal or Vulkan), the same code path.
//   node viewport-sheet.mjs sheet <out> <sheets dir> [--right page-kernel|kernel]
//     per frame the measure (three.png against the right picture), one side by side image per frame (three.js left,
//     kernel right) into <sheets dir>, and the summary (<out>/measure-<right>.json).
import { existsSync, mkdirSync, readFileSync, writeFileSync, readdirSync } from "node:fs";
import { join, resolve } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

const KERNEL = resolve(fileURLToPath(new URL("../../..", import.meta.url)));
const { launch, open, settle, sleep } = await import(pathToFileURL(join(KERNEL, "tools/oracle/screen/studio.mjs")).href);
const { SETUP, STATE, DRAW } = await import(pathToFileURL(join(KERNEL, "tools/oracle/screen/page.js")).href);
const { readPng, writePng, shrink } = await import(pathToFileURL(join(KERNEL, "tools/oracle/picture/png.mjs")).href);

const argv = process.argv.slice(2), pos = [], opt = {};
for (let i = 0; i < argv.length; i++) { if (argv[i].startsWith("--")) opt[argv[i].slice(2)] = argv[++i]; else pos.push(argv[i]); }
const [command] = pos;

/** The picture group's measure (tools/oracle/picture/compare.mjs pictureMeasure, copied: that file runs its CLI on import). */
function pictureMeasure(a, b) {
	if (a.width !== b.width || a.height !== b.height) return { size: false, pass: false, why: `${a.width}x${a.height} against ${b.width}x${b.height}` };
	const n = a.width * a.height; let le8 = 0, sum = 0, max = 0;
	for (let i = 0; i < n; i++) {
		const s = i * 4; const d = Math.max(Math.abs(a.rgba[s] - b.rgba[s]), Math.abs(a.rgba[s + 1] - b.rgba[s + 1]), Math.abs(a.rgba[s + 2] - b.rgba[s + 2]), Math.abs(a.rgba[s + 3] - b.rgba[s + 3]));
		if (d <= 8) le8++; sum += d; if (d > max) max = d;
	}
	const W = 480, H = Math.max(1, Math.round((480 * a.height) / a.width)), sa = shrink(a, W, H), sb = shrink(b, W, H);
	let smallSum = 0; for (let i = 0; i < W * H; i++) { const s = i * 4; smallSum += Math.max(Math.abs(sa.rgba[s] - sb.rgba[s]), Math.abs(sa.rgba[s + 1] - sb.rgba[s + 1]), Math.abs(sa.rgba[s + 2] - sb.rgba[s + 2]), Math.abs(sa.rgba[s + 3] - sb.rgba[s + 3])); }
	const ea = edges(sa), eb = edges(sb), near = (e, x, y) => { for (let dy = -1; dy <= 1; dy++) for (let dx = -1; dx <= 1; dx++) { const X = x + dx, Y = y + dy; if (X >= 0 && Y >= 0 && X < W && Y < H && e[Y * W + X]) return true; } return false; };
	let na = 0, nb = 0, ma = 0, mb = 0;
	for (let y = 0; y < H; y++) for (let x = 0; x < W; x++) { const i = y * W + x; if (ea[i]) { na++; if (near(eb, x, y)) ma++; } if (eb[i]) { nb++; if (near(ea, x, y)) mb++; } }
	const precision = na ? ma / na : 1, recall = nb ? mb / nb : 1, f1 = precision + recall ? (2 * precision * recall) / (precision + recall) : 0;
	const r = { size: true, le8: le8 / n, mean: sum / n, max, small: { width: W, height: H, mean: smallSum / (W * H), edgeF1: na + nb ? f1 : 1, edges: [na, nb] } };
	r.pass = r.le8 >= 0.99 && r.mean <= 2;
	return r;
}
function edges({ width: W, height: H, rgba }) {
	const L = new Float64Array(W * H), e = new Uint8Array(W * H);
	for (let i = 0; i < W * H; i++) L[i] = 0.2126 * rgba[i * 4] + 0.7152 * rgba[i * 4 + 1] + 0.0722 * rgba[i * 4 + 2];
	for (let y = 1; y < H - 1; y++) for (let x = 1; x < W - 1; x++) {
		const p = (dx, dy) => L[(y + dy) * W + x + dx];
		const gx = p(1, -1) + 2 * p(1, 0) + p(1, 1) - p(-1, -1) - 2 * p(-1, 0) - p(-1, 1), gy = p(-1, 1) + 2 * p(0, 1) + p(1, 1) - p(-1, -1) - 2 * p(0, -1) - p(1, -1);
		if (Math.hypot(gx, gy) > 64) e[y * W + x] = 1;
	}
	return e;
}

/** Hides every element but `keep` (a selector) and its ancestors, so a screenshot holds that canvas only. */
const SOLO = keep => `(() => {
	let s = document.getElementById("__solo"); if (!s) { s = document.createElement("style"); s.id = "__solo"; document.head.appendChild(s); }
	s.textContent = "body * { visibility: hidden !important; } ${keep} { visibility: visible !important; } html, body { background: #000 !important; }";
})()`;
const UNSOLO = `document.getElementById("__solo")?.remove()`;

async function shotOf(cdp, rect, dpr) {
	const [x, y, w, h] = rect;
	const r = await cdp.send("Page.captureScreenshot", { format: "png", clip: { x, y, width: w, height: h, scale: 1 }, captureBeyondViewport: false });
	const png = readPng(Buffer.from(r.data, "base64"));
	return png;
}

async function capture() {
	const [, corpus, out] = pos;
	const port = Number(opt.port ?? 5671), cdpPort = Number(opt.cdp ?? 5672);
	const plan = JSON.parse(readFileSync(join(corpus, "plan.json"), "utf8"));
	const children = [], cleanups = [];
	const cdp = await launch({ cdpPort, children, cleanups });
	const url = `http://127.0.0.1:${port}/app/`;
	mkdirSync(out, { recursive: true });
	const log = [];
	try {
		for (const [i, entry] of plan.sheet.entries()) {
			if (opt.only && !entry.id.includes(opt.only)) continue;
			const name = `${String(i + 1).padStart(2, "0")}-${entry.id}`, dir = join(out, name);
			mkdirSync(dir, { recursive: true });
			const row = { name, id: entry.id, frame: entry.frame };
			const t0 = Date.now();
			try {
				await open(cdp, url, join(corpus, "docs", `${entry.id}.json`));
				const errorsBefore = [];
				// --finish off: the page's own "Toon look" setting off (its QA hook), so the three.js viewport draws the
				// stock lit picture the kernel's viewport draws (the finish passes are not bound into it; PORT-page.md)
				if (opt.finish === "off") row.finish = await cdp.evaluate(`window.__cozyFinish ? window.__cozyFinish("off") : null`);
				await cdp.evaluate(`window.__cozyclay.scrub(${entry.frame})`);
				await settle(cdp, 6); await sleep(400); await settle(cdp, 3);
				const setup = await cdp.evaluate(SETUP), state = await cdp.evaluate(STATE);
				writeFileSync(join(dir, "setup.json"), JSON.stringify(setup));
				writeFileSync(join(dir, "state.json"), JSON.stringify(state));
				const pane = setup.mainPane;
				await cdp.evaluate(SOLO("canvas[data-engine]")); await settle(cdp, 3);
				writeFileSync(join(dir, "three.png"), writePng(await shotOf(cdp, pane, setup.dpr)));
				await cdp.evaluate(UNSOLO);
				row.threeMs = Date.now() - t0;
				const hook = await cdp.evaluate(`Boolean(window.__cozyclayKernelView)`);
				if (hook) {
					const t1 = Date.now();
					const painted = await cdp.evaluate(`(async () => { const h = window.__cozyclayKernelView; h.open(${JSON.stringify(setup)}, ${JSON.stringify(state)}); await h.painted(); return h.paint(); })()`);
					row.paintMs = Date.now() - t1;
					const d3 = await cdp.evaluate(DRAW), dk = await cdp.evaluate(`window.__cozyclayKernelView.draw()`);
					const names = d => { const m = {}; for (const it of d?.items ?? []) { const k = `${it.kind} ${it.name || "-"} L${it.layers} ${(it.materials ?? []).map(x => x.type).join("+")}`; m[k] = (m[k] ?? 0) + 1; } return m; };
					const brief = d => ({ background: d?.background, fog: d?.fog, items: d?.items?.length, lights: d?.lights?.map(l => [l.type, l.color, l.intensity]), names: names(d) });
					writeFileSync(join(dir, "draws.json"), JSON.stringify({ three: brief(d3), kernel: brief(dk) }, null, 1));
					row.page = painted;
					row.info = await cdp.evaluate(`(() => { const i = window.__cozyclayKernelView.info(); return { gpu: i.gpu, gpuFailed: i.gpuFailed, failed: i.failed }; })()`);
					writeFileSync(join(dir, "page-kernel.json"), JSON.stringify({ ...painted, info: row.info, ms: row.paintMs }));
					if (painted?.last) {
						await cdp.evaluate(SOLO("canvas[data-kernel-view]")); await settle(cdp, 3);
						writeFileSync(join(dir, "page-kernel.png"), writePng(await shotOf(cdp, pane, setup.dpr)));
						await cdp.evaluate(UNSOLO);
					}
				}
				row.ok = true;
			} catch (error) {
				row.ok = false; row.error = String(error?.message ?? error);
			}
			log.push(row);
			console.log(`${name}: ${row.ok ? "ok" : "failed " + row.error}${row.page ? (row.page.last ? ` kernel ${row.page.last.width}x${row.page.last.height} (${row.page.last.sign}) ${row.paintMs} ms` : ` kernel failed: ${row.page.failed}`) : ""}`);
		}
	} finally {
		writeFileSync(join(out, "capture-log.json"), JSON.stringify(log, null, 1));
		cdp.close();
		for (const c of children) c.kill();
		await sleep(300);
		for (const f of cleanups) { try { f(); } catch { /* the profile goes with the process */ } }
	}
}

function sideBySide(a, b) {
	const gap = 8, W = a.width + gap + b.width, H = Math.max(a.height, b.height), rgba = new Uint8Array(W * H * 4).fill(255);
	const put = (img, ox) => { for (let y = 0; y < img.height; y++) rgba.set(img.rgba.subarray(y * img.width * 4, (y + 1) * img.width * 4), (y * W + ox) * 4); };
	put(a, 0); put(b, a.width + gap);
	return { width: W, height: H, rgba };
}

function sheet() {
	const [, out, sheets] = pos;
	const right = opt.right ?? "page-kernel";
	mkdirSync(sheets, { recursive: true });
	const rows = [];
	for (const name of readdirSync(out).sort()) {
		const dir = join(out, name);
		if (!existsSync(join(dir, "three.png"))) continue;
		const three = readPng(readFileSync(join(dir, "three.png")));
		if (!existsSync(join(dir, `${right}.png`))) { rows.push({ name, missing: right }); continue; }
		const mine = readPng(readFileSync(join(dir, `${right}.png`)));
		const m = pictureMeasure(three, mine);
		rows.push({ name, ...m });
		const b = mine.width === three.width && mine.height === three.height ? mine : mine;
		writeFileSync(join(sheets, `${name}-${right}.png`), writePng(sideBySide(three, b)));
		console.log(`${name}: ${m.size ? `le8 ${(m.le8 * 100).toFixed(1)}% mean ${m.mean.toFixed(2)} max ${m.max} edgeF1 ${m.small.edgeF1.toFixed(3)} ${m.pass ? "PASS" : "differs"}` : m.why}`);
	}
	const measured = rows.filter(r => r.size !== undefined);
	const summary = { right, frames: rows.length, measured: measured.length, pass: measured.filter(r => r.pass).length, missing: rows.filter(r => r.missing).length, rows };
	writeFileSync(join(out, `measure-${right}.json`), JSON.stringify(summary, null, 1));
	console.log(`viewport pictures (${right}): ${summary.pass} of ${summary.measured} pass; ${summary.missing} missing`);
}

if (command === "capture") await capture();
else if (command === "sheet") sheet();
else { console.error("usage: viewport-sheet.mjs capture <picture corpus> <out> | sheet <out> <sheets dir>"); process.exit(2); }
