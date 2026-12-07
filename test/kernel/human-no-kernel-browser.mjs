#!/usr/bin/env node
// A human project never loads the scene kernel: the same fixture opened as form "human" and as form "box"; the page's
// resource list (every file it fetched, buffer widened before the bundle runs) names the kernel's files only for box.
import assert from "node:assert/strict";
import { writeFileSync } from "node:fs";
import { openBrowser, loadStudio, fixture, waitFor, outFile } from "./browser-harness.mjs";

const OUT = outFile("human-no-kernel.json");
const b = await openBrowser();
const rows = [];
let failed = null;
try {
	await b.cdp.send("Page.addScriptToEvaluateOnNewDocument", { source: "performance.setResourceTimingBufferSize(100000);" });
	for (const form of ["human", "box"]) {
		await loadStudio(b.cdp, { ...fixture("01-sit-walk"), form });
		await b.cdp.evaluate("new Promise(r => setTimeout(r, 5000))");
		const files = await b.cdp.evaluate("performance.getEntriesByType('resource').map(e => e.name)");
		const kernel = files.filter(name => /cc-kernel\.wasm|\/kernel\/(box-kernel|scene-kernel|kernel-wasm|kernel-doc|kernel-probe|page-adapter)\.js/.test(name));
		const row = { form, files: files.length, kernelFiles: kernel.map(name => new URL(name).pathname), hook: await b.cdp.evaluate("Boolean(window.__cozyclayKernel)"), drawnBehind: await b.cdp.evaluate("typeof window.__cozyclayBoxPerson?.drawn?.boxPersonFacts === 'function'"), probe: await b.cdp.evaluate("window.__cozyclayBoxPerson?.kernel === true ? 'kernel' : window.__cozyclayBoxPerson ? 'drawn' : 'none'") };
		rows.push(row);
		console.log(JSON.stringify(row));
	}
	assert.deepEqual(rows[0].kernelFiles, [], "a human project fetches no kernel file");
	assert.equal(rows[0].hook, false); assert.equal(rows[0].probe, "drawn");
	assert.ok(rows[1].kernelFiles.some(name => name.endsWith("cc-kernel.wasm")), "a box project fetches the kernel");
	assert.equal(rows[1].probe, "kernel");
	assert.equal(rows[1].drawnBehind, true, "the drawn-scene probe stands behind the kernel's for what the kernel leaves out");
	console.log("PASS a human project loads no kernel file and keeps the drawn-scene probe; a box project loads the kernel and measures with it");
} catch (error) { failed = error; console.error(error); }
finally { writeFileSync(OUT, JSON.stringify({ rows, failed: failed ? String(failed.stack ?? failed) : null }, null, 2)); await b.close(); }
process.exit(failed ? 1 : 0);
