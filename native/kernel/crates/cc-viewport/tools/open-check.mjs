#!/usr/bin/env node
// Saved projects open in the Studio with no error: each project opened in a fresh page of this tree's dev server
// (run it with or without COZYCLAY_KERNEL_VIEW=1), the page's uncaught exceptions and console errors collected until it
// has settled, and, with the switch on, what the kernel's viewport did (session opened, WebGPU device, a paint).
// The project is seeded as the screen oracle opens it, then opened again through the page's own Open.
//   node open-check.mjs <out.json> <project file>... [--port 5671] [--cdp 5672]
import { readFileSync, writeFileSync } from "node:fs";
import { basename, join, resolve } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

const KERNEL = resolve(fileURLToPath(new URL("../../..", import.meta.url)));
const { launch, open, settle, sleep } = await import(pathToFileURL(join(KERNEL, "tools/oracle/screen/studio.mjs")).href);
const argv = process.argv.slice(2), pos = [], opt = {};
for (let i = 0; i < argv.length; i++) { if (argv[i].startsWith("--")) opt[argv[i].slice(2)] = argv[++i]; else pos.push(argv[i]); }
const [out, ...files] = pos;
const url = `http://127.0.0.1:${Number(opt.port ?? 5671)}/app/`;
const rows = [];
for (const file of files) {
	const children = [], cleanups = [];
	const row = { project: basename(file), errors: [] };
	try {
		const cdp = await launch({ cdpPort: Number(opt.cdp ?? 5672), children, cleanups });
		await cdp.send("Runtime.enable");
		cdp.listen(m => {
			if (m.method === "Runtime.exceptionThrown") row.errors.push(`exception: ${m.params.exceptionDetails?.exception?.description ?? m.params.exceptionDetails?.text}`.slice(0, 300));
			if (m.method === "Runtime.consoleAPICalled" && m.params.type === "error") row.errors.push(`console.error: ${m.params.args.map(a => a.value ?? a.description ?? "").join(" ")}`.slice(0, 300));
		});
		await open(cdp, url, file);
		// then the page's own Open (the user's path, __cozyclayProject.open: readProjectDocument, applyProject), which
		// carries the project's form (a box project) where the seeded start does not
		const opened = await cdp.evaluate(`window.__cozyclayProject.open(${JSON.stringify(readFileSync(file, "utf8"))}).then(r => ({ ok: r.ok, reason: r.reason ?? null }))`);
		if (!opened?.ok) row.errors.push(`project.open: ${opened?.reason}`);
		await sleep(2500); await settle(cdp, 6);
		row.form = await cdp.evaluate(`globalThis.__cozyclayKernel ? (globalThis.__cozyclayKernel.form ?? "box") : null`);
		row.kernelView = await cdp.evaluate(`(async () => { const h = globalThis.__cozyclayKernelView; if (!h) return null; await h.painted(); const i = h.info(); return { opened: i.opened, gpu: Boolean(i.gpu), gpuFailed: i.gpuFailed, failed: i.failed, paints: i.canvas?.paints ?? 0, sign: i.canvas?.last?.sign ?? null, canvasFailed: i.canvas?.failed ?? null }; })()`);
		cdp.close();
	} catch (error) {
		row.errors.push(`open: ${String(error?.message ?? error)}`);
	}
	for (const c of children) c.kill();
	await sleep(300);
	for (const f of cleanups) { try { f(); } catch { /* gone with the process */ } }
	rows.push(row);
	console.log(`${row.project}: ${row.errors.length} errors; form ${row.form}; kernel view ${JSON.stringify(row.kernelView)}`);
	for (const e of row.errors) console.log(`  ${e}`);
}
writeFileSync(out, JSON.stringify(rows, null, 1));
