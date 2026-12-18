#!/usr/bin/env node
// What the Studio page mounts as its viewport, per project: GL contexts the page asked for (every getContext call on a
// canvas or an offscreen canvas, counted by kind from before the page's first script), the viewport canvases
// (`canvas[data-engine]` and what drew them), react-three-fiber roots, and what element lies at given window points.
// Run it against this tree's dev server with or without COZYCLAY_KERNEL_VIEW=1.
//   node input-mount.mjs <out.json> <project file>... [--port 5860] [--cdp 5861] [--at x,y;x,y]
import { writeFileSync } from "node:fs";
import { basename, join, resolve } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

const KERNEL = resolve(fileURLToPath(new URL("../../..", import.meta.url)));
const { launch, open, settle, sleep } = await import(pathToFileURL(join(KERNEL, "tools/oracle/screen/studio.mjs")).href);
const argv = process.argv.slice(2), pos = [], opt = {};
for (let i = 0; i < argv.length; i++) { if (argv[i].startsWith("--")) opt[argv[i].slice(2)] = argv[++i]; else pos.push(argv[i]); }
const [out, ...files] = pos;
const url = `http://127.0.0.1:${Number(opt.port ?? 5860)}/app/`;
const points = (opt.at ?? "").split(";").filter(Boolean).map(p => p.split(",").map(Number));

// counts every context a canvas hands out, before any page script runs
const COUNT = `(() => {
	const counts = globalThis.__glContexts = {};
	const wrap = proto => { const get = proto.getContext; proto.getContext = function (kind, ...rest) { const ctx = get.call(this, kind, ...rest); if (ctx) counts[kind] = (counts[kind] ?? 0) + 1; return ctx; }; };
	wrap(HTMLCanvasElement.prototype);
	if (globalThis.OffscreenCanvas) wrap(OffscreenCanvas.prototype);
})()`;
const READ = (pts) => `(() => {
	const canvases = [...document.querySelectorAll("canvas")].map(c => ({ engine: c.dataset.engine ?? null, kernel: c.dataset.kernelView ?? null, size: [c.width, c.height], rect: (b => [b.x, b.y, b.width, b.height])(c.getBoundingClientRect()), cursor: c.style.cursor }));
	const at = ${JSON.stringify(pts)}.map(([x, y]) => { const e = document.elementFromPoint(x, y); return { x, y, tag: e?.tagName ?? null, engine: e?.dataset?.engine ?? null, cls: typeof e?.className === "string" ? e.className.slice(0, 80) : null }; });
	const k = globalThis.__cozyclayKernelView;
	return { gl: globalThis.__glContexts, webgl: Object.entries(globalThis.__glContexts ?? {}).filter(([kind]) => /webgl/.test(kind)).reduce((n, [, c]) => n + c, 0),
		threeCanvases: canvases.filter(c => /three/i.test(c.engine ?? "")).length, canvases, at, kernelView: k ? k.info() : null };
})()`;
const rows = [];
for (const file of files) {
	const children = [], cleanups = [];
	const row = { project: basename(file), errors: [] };
	try {
		const cdp = await launch({ cdpPort: Number(opt.cdp ?? 5861), children, cleanups });
		await cdp.send("Page.enable");
		await cdp.send("Page.addScriptToEvaluateOnNewDocument", { source: COUNT });
		await cdp.send("Runtime.enable");
		cdp.listen(m => {
			if (m.method === "Runtime.exceptionThrown") row.errors.push(`exception: ${m.params.exceptionDetails?.exception?.description ?? m.params.exceptionDetails?.text}`.slice(0, 300));
			if (m.method === "Runtime.consoleAPICalled" && m.params.type === "error") row.errors.push(`console.error: ${m.params.args.map(a => a.value ?? a.description ?? "").join(" ")}`.slice(0, 300));
		});
		await open(cdp, url, file);
		await sleep(1000); await settle(cdp, 6);
		Object.assign(row, await cdp.evaluate(READ(points)));
		cdp.close();
	} catch (error) {
		row.errors.push(`open: ${String(error?.message ?? error)}`);
	}
	for (const c of children) c.kill();
	await sleep(300);
	for (const f of cleanups) { try { f(); } catch { /* gone with the process */ } }
	rows.push(row);
	console.log(`${row.project}: webgl ${row.webgl} ${JSON.stringify(row.gl)}; three.js canvases ${row.threeCanvases}; errors ${row.errors.length}; at ${JSON.stringify(row.at)}`);
}
writeFileSync(out, JSON.stringify(rows, null, 1));
