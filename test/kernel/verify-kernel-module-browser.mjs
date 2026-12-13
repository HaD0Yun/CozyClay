#!/usr/bin/env node
// Both forms use the same document and viewport code. Only a box project installs the box probe.
import assert from "node:assert/strict";
import { writeFileSync } from "node:fs";
import { openBrowser, loadStudio, fixture, outFile, waitFor } from "./browser-harness.mjs";

const OUT = outFile("kernel-module.json");
const b = await openBrowser();
const rows = [];
let failed = null;
try {
	await b.cdp.send("Page.addScriptToEvaluateOnNewDocument", { source: "performance.setResourceTimingBufferSize(100000);" });
	for (const form of ["human", "box"]) {
		await loadStudio(b.cdp, { ...fixture("01-sit-walk"), form });
		await waitFor("document and probe", () => b.cdp.evaluate("Boolean(window.__cozyclayKernel && window.__cozyclayBoxPerson)"));
		const files = await b.cdp.evaluate("performance.getEntriesByType('resource').map(e => e.name)");
		const paths = files.map(name => new URL(name).pathname);
		const modules = paths.filter(path => /\/(cc-kernel|cc_viewport_bg)(?:-[\w-]+)?\.wasm$/.test(path));
		const boxCode = paths.filter(path => /\/kernel\/(box-kernel|kernel-probe)\.js$/.test(path));
		const row = {
			form, modules, boxCode, hook: await b.cdp.evaluate("Boolean(window.__cozyclayKernel)"),
			drawnBehind: await b.cdp.evaluate("typeof window.__cozyclayBoxPerson?.drawn?.boxPersonFacts === 'function'"),
			probe: await b.cdp.evaluate("window.__cozyclayBoxPerson?.kernel === true ? 'kernel' : window.__cozyclayBoxPerson ? 'drawn' : 'none'"),
		};
		rows.push(row);
		console.log(JSON.stringify(row));
	}
	for (const row of rows) {
		assert.equal(row.hook, true);
		assert.equal(row.modules.length, 1, row.form + " must load exactly one module");
	}
	assert.deepEqual(rows[0].modules, rows[1].modules);
	assert.deepEqual(rows[0].boxCode, [], "human projects do not load the box probe");
	assert.equal(rows[0].probe, "drawn");
	assert.equal(rows[1].probe, "kernel");
	assert.equal(rows[1].drawnBehind, true, "the drawn-scene probe covers what the box probe leaves out");
	console.log("PASS one shared module per page, with the correct probe for each project form");
} catch (error) { failed = error; console.error(error); }
finally { writeFileSync(OUT, JSON.stringify({ rows, failed: failed ? String(failed.stack ?? failed) : null }, null, 2)); await b.close(); }
process.exit(failed ? 1 : 0);
