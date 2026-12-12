#!/usr/bin/env node
// The recorded cases replayed through the viewport session in its WASM build (cc-wasm's `view.*` methods, the module
// the page loads under COZYCLAY_KERNEL_VIEW: src/kernel/view-wasm.js), with no browser: the case's setup and the JS
// start state open the session, the start draws scrub the first, middle and last frame and come back to frame 0 (as
// oracle.mjs `draws`), then every step's events go in as the page would send them. Writes <out>/<id>.json in the
// oracle's output shape, so compare.mjs judges it against the JS page's output (`js-a`).
// Usage: node wasm-replay.mjs <cc-kernel.wasm with view.*> <cases> <js-a> <out> [--only prefix]
import { readdirSync, readFileSync, writeFileSync, mkdirSync } from "node:fs";
import { join } from "node:path";
import { pathToFileURL, fileURLToPath } from "node:url";

const argv = process.argv.slice(2);
const only = argv.includes("--only") ? argv[argv.indexOf("--only") + 1] : "";
const [wasmFile, casesDir, jsDir, outDir] = argv.filter((x, i) => !x.startsWith("--") && !(i > 0 && argv[i - 1].startsWith("--")));
const root = fileURLToPath(new URL("../../../../../..", import.meta.url));
const { viewModule } = await import(pathToFileURL(join(root, "src/kernel/view-wasm.js")).href);
mkdirSync(outDir, { recursive: true });
const names = readdirSync(casesDir).filter(n => n.endsWith(".json") && !n.startsWith("log-") && n.startsWith(only)).sort();
const t0 = performance.now();
let steps = 0, failed = 0;
for (const name of names) {
	const kase = JSON.parse(readFileSync(join(casesDir, name), "utf8"));
	const js = JSON.parse(readFileSync(join(jsDir, name), "utf8"));
	// a fresh module per case, as the oracle opens a fresh browser per project
	const kernel = await viewModule(readFileSync(wasmFile));
	const out = { id: kase.id, setup: kase.setup, start: null, draws: [], steps: [] };
	try {
		out.start = kernel.view("view.open", { setup: kase.setup, state: js.start }).state;
		const frames = [...new Set([0, Math.floor((kase.setup.frameCount - 1) / 2), Math.max(0, kase.setup.frameCount - 1)])];
		for (const frame of frames) out.draws.push(kernel.view("view.draw", { frame }));
		kernel.view("view.input", { events: [{ type: "frame", frame: 0 }] });
		let before = JSON.stringify(out.start.doc);
		for (const step of kase.inputs) {
			const answer = kernel.view("view.input", { events: step.events });
			const text = JSON.stringify(answer.state.doc);
			const state = text === before ? { ...answer.state, doc: "same" } : answer.state;
			before = text;
			const row = { gesture: step.gesture, state, moves: answer.moves };
			if (step.gesture.kind === "frame") row.draw = kernel.view("view.draw", {});
			out.steps.push(row);
			steps += 1;
		}
	} catch (error) {
		failed += 1;
		console.error(`${kase.id}: ${error.message}`);
	}
	writeFileSync(join(outDir, name), JSON.stringify(out));
}
console.log(JSON.stringify({ cases: names.length, steps, failed, ms: Math.round(performance.now() - t0) }));
