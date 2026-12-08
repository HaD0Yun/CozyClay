// motion-fit.mjs is not traced: it keeps state between calls (its Maps of boxes, bodies and touches by key), which a
// replay would change. The told modules' traces, taken with the motion oracle's tracer (../trace.mjs: pools of recorded calls, each slimmed
// to the inputs it read and replayed alone before it is kept) while oracle-compile.mjs or oracle-answer.mjs runs the
// JS original. Which modules: MODULES below, by folder of the tree. An async export is not wrapped (a promise is no
// value a trace can hold): those are checked by the oracles' whole outputs. Module keys: "<folder>/<file stem>".
import { execFileSync } from "node:child_process";
import { register } from "node:module";
import { mkdirSync, mkdtempSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { pathToFileURL } from "node:url";

/** The told group's JS modules that are traced (the ones its port covers and that hold no three.js object in their
 *  calls), as "<folder key>/<file>" with the folder keys of FOLDERS. */
export const FOLDERS = { pi: "src/lowvis/pi", studio: "src/lowvis/studio", agent: "bin/agent", lowvis: "src/lowvis" };
export const MODULES = [
	"pi/answer-parts.mjs", "pi/balance.mjs", "pi/bodies.mjs", "pi/edit.mjs", "pi/figure.mjs", "pi/gaps.mjs", "pi/held-rows.mjs", "pi/hush.mjs",
	"pi/inside.mjs", "pi/instances.mjs", "pi/load-rows.mjs", "pi/low-rows.mjs", "pi/manual-parts.mjs", "pi/measure.mjs", "pi/offender.mjs",
	"pi/outline.mjs", "pi/palm-rows.mjs", "pi/placed.mjs", "pi/prompt.mjs", "pi/reach-why.mjs", "pi/render.mjs", "pi/scene-problems.mjs",
	"pi/shapes.mjs", "pi/span.mjs", "pi/told.mjs", "pi/walk-told.mjs",
	"studio/attach.js", "studio/carried.js", "studio/contacts.js", "studio/figure.js", "studio/install.js", "studio/line-objects.js",
	"studio/parts.js", "studio/scene-pick.js", "studio/scene.js", "studio/take.js",
	"agent/motion-facts.mjs", "agent/motion-props.mjs", "agent/motion-sides.mjs", "agent/motion-request.mjs", "agent/motion-left.mjs", "agent/motion-since.mjs", "agent/motion-leftovers.mjs", "agent/motion-kept.mjs", "agent/motion-engine.mjs", "lowvis/jumps.js",
];
export const keyOf = m => m.replace(/\.m?js$/, "");

export async function installTold({ tree, pool }) {
	const trace = await import("../trace.mjs");
	// the pool size: ../trace.mjs takes it from its install, here given a folder with no module (it wraps nothing)
	trace.install({ engineDir: mkdtempSync(join(tmpdir(), "told-trace-none-")), pool });
	const files = Object.fromEntries(MODULES.map(m => { const [f, file] = m.split("/"); return [keyOf(m), pathToFileURL(join(tree, FOLDERS[f], file)).href]; }));
	// export names and kinds, read in a child process (this process must load the modules wrapped)
	const kinds = JSON.parse(execFileSync(process.execPath, ["--input-type=module", "-e", `
		const files = ${JSON.stringify(files)}, out = {};
		for (const [k, url] of Object.entries(files)) { const ns = await import(url); out[k] = Object.fromEntries(Object.entries(ns).map(([n, v]) => [n, typeof v === "function" && v.constructor?.name === "AsyncFunction" ? "async" : typeof v])); }
		console.log(JSON.stringify(out));`], { encoding: "utf8", env: process.env, maxBuffer: 1 << 26 }));
	register("./trace-hooks.mjs", import.meta.url, { data: { wrap: Object.fromEntries(Object.entries(files).map(([k, u]) => [u, k])), tracer: pathToFileURL(join(import.meta.dirname, "../trace.mjs")).href, kinds } });
	return trace;
}

/** Writes the pools (../trace.mjs finish) under <dir>/pool/<folder>/<module>.<function>.jsonl. */
export function finishTold(trace, dir) {
	for (const f of Object.keys(FOLDERS)) mkdirSync(join(dir, "pool", f), { recursive: true });
	trace.finish(dir);
}
