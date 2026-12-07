#!/usr/bin/env node
// A document the kernel wrote, opened by the base's Studio: each fixture script is evaluated by the kernel (the WASM
// module, in Node) on a new box project, the document is seeded into the base page and into this page as the project
// a reload finds, and what each page then autosaves is compared with the kernel's records (objects, cast rows,
// shots, timeline length), field by field. A page that does not mount (a render crash) fails the fixture. This page
// must also keep the kernel block through its load and save, and its own kernel must know the script's names.
// BASE_URL (default http://127.0.0.1:5606/app/) and STUDIO_URL (default http://127.0.0.1:5604/app/).
import { readFileSync, writeFileSync } from "node:fs";
import { openBrowser, waitFor, seedScript, FIXTURES, outFile } from "./browser-harness.mjs";
import { loadKernelWasm, kernelResult } from "../../src/kernel/kernel-wasm.js";
import { activeScene } from "../../src/kernel/kernel-doc.js";

const SIDES = { base: process.env.BASE_URL ?? "http://127.0.0.1:5606/app/", ui: process.env.STUDIO_URL ?? "http://127.0.0.1:5604/app/" };
const OUT = outFile("kernel-doc-in-base.json");
const NAMES = (process.env.FIXTURES ?? "01-sit-walk,02-lie,03-multi-shot,04-stacked-nested,05-overlap-gap,07-empty").split(",");
const kernel = await loadKernelWasm();
const b = await openBrowser();
const errors = [];
b.cdp.on?.("Runtime.exceptionThrown", event => errors.push(String(event?.exceptionDetails?.exception?.description ?? event?.exceptionDetails?.text ?? "").slice(0, 200)));

function differences(a, c, path = "") {
	if (JSON.stringify(a) === JSON.stringify(c)) return [];
	if (a && c && typeof a === "object" && typeof c === "object") return [...new Set([...Object.keys(a), ...Object.keys(c)])].flatMap(key => differences(a[key], c[key], `${path}.${key}`));
	return [{ path, kernel: a, page: c }];
}
async function open(url, project) {
	const origin = new URL(url).origin;
	await b.cdp.send("Storage.clearDataForOrigin", { origin, storageTypes: "all" });
	if (b.cdp.seedId) await b.cdp.send("Page.removeScriptToEvaluateOnNewDocument", { identifier: b.cdp.seedId });
	const flag = `seed-${Date.now()}-${Math.random()}`;
	b.cdp.seedId = (await b.cdp.send("Page.addScriptToEvaluateOnNewDocument", { source: `if (!sessionStorage.getItem(${JSON.stringify(flag)})) { sessionStorage.setItem(${JSON.stringify(flag)}, "1"); ${seedScript(project)} }` })).identifier;
	const loaded = b.cdp.once("Page.loadEventFired");
	await b.cdp.send("Page.navigate", { url });
	await loaded;
	await waitFor("Studio", () => b.cdp.evaluate("Boolean(document.querySelector('canvas')) && Boolean(window.__cozyclay)"), { timeoutMs: 60000 });
	await b.cdp.evaluate("new Promise(r => setTimeout(r, 3000))");
	return b.cdp.evaluate(`(() => { const saved = JSON.parse(localStorage.getItem("cozyclay.scenes.v5")), scene = saved.scenes.find(s => s.id === saved.activeSceneId) ?? saved.scenes[0]; return { objects: scene.objects, characters: scene.stage.characters, shots: scene.shotDocument?.shots ?? [], frameCount: scene.shotDocument?.frameCount ?? 360, kernelNames: scene.stage.kernel?.names?.length ?? null, known: window.__cozyclayKernel ? window.__cozyclayKernel.bridge.call("inspect", { topic: "names" }).names.length : null, drawn: { objects: window.__cozyclay.objects.length, characters: window.__cozyclay.characters.length } }; })()`);
}

const rows = [];
let failed = null;
try {
	for (const name of NAMES) {
		const script = readFileSync(new URL(`scripts/${name}.script`, FIXTURES), "utf8");
		kernelResult(kernel.call({ method: "new", session: name, params: { form: "box" } }));
		if (script.trim()) kernelResult(kernel.call({ method: "eval", session: name, params: { script } }));
		const document = kernelResult(kernel.call({ method: "doc", session: name })).document, scene = activeScene(document);
		const want = { objects: scene.objects, characters: scene.stage.characters, shots: scene.shotDocument?.shots ?? [], frameCount: scene.shotDocument?.frameCount ?? 360 };
		const row = { fixture: name, kernel: { objects: want.objects.length, people: want.characters.length, shots: want.shots.length, names: scene.stage.kernel?.names?.length ?? 0 } };
		for (const [side, url] of Object.entries(SIDES)) {
			try {
				const got = await open(url, document);
				const diff = differences(want, { objects: got.objects, characters: got.characters, shots: got.shots, frameCount: got.frameCount });
				row[side] = { opened: true, drawn: got.drawn, kernelNames: got.kernelNames, known: got.known, different: diff.length, paths: [...new Set(diff.map(d => d.path.replace(/\.\d+\./g, ".N.").replace(/\.\d+$/, ".N")))].slice(0, 12), first: diff.slice(0, 3) };
			} catch (error) { row[side] = { opened: false, error: String(error.message).slice(0, 200) }; }
		}
		row.sameInBoth = JSON.stringify(row.base?.paths) === JSON.stringify(row.ui?.paths) && row.base?.different === row.ui?.different;
		rows.push(row);
		console.log(`${row.base?.opened && row.ui?.opened ? "opened" : "FAILED"} ${name}: kernel ${JSON.stringify(row.kernel)}; base drew ${JSON.stringify(row.base?.drawn)}, ${row.base?.different} fields differ from the kernel's records; this page drew ${JSON.stringify(row.ui?.drawn)}, ${row.ui?.different} differ${row.sameInBoth ? " (the same fields in both)" : ""}; kernel block kept: base ${row.base?.kernelNames}, this page ${row.ui?.kernelNames}`);
		for (const path of row.base?.paths ?? []) console.log(`   base: ${path}`);
		if (!row.sameInBoth) for (const path of row.ui?.paths ?? []) console.log(`   ui  : ${path}`);
	}
	if (rows.some(row => !row.base?.opened || !row.ui?.opened)) throw new Error("a kernel document did not open");
	// this page carries the kernel block through its load and save, and its own kernel knows the script's names (CONTRACT.md 5, 17.9)
	const lost = rows.filter(row => (row.ui.kernelNames ?? 0) !== row.kernel.names || row.ui.known !== row.kernel.names);
	if (lost.length) throw new Error(`the kernel block did not come through this page: ${lost.map(row => `${row.fixture} ${row.ui.kernelNames}/${row.ui.known} of ${row.kernel.names}`).join(", ")}`);
	if (rows.some(row => row.base.different || row.ui.different)) throw new Error("a page changed a record of a kernel document on opening it");
	console.log(`PASS ${rows.length} kernel documents open in the base page and in this page with every record as the kernel wrote it; this page keeps the kernel block (the base page drops it: it rebuilds the stage from the fields it knows)`);
} catch (error) { failed = error; console.error(error); }
finally { writeFileSync(OUT, JSON.stringify({ rows, errors: errors.slice(0, 20), failed: failed ? String(failed.stack ?? failed) : null }, null, 2)); await b.close(); }
process.exit(failed ? 1 : 0);
