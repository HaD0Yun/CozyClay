#!/usr/bin/env node
// A call whose scene and spec, as the tool would build them (the Studio's drawn shapes, bodies and look set on them), are
// those of the last compile is answered from that compile (src/lowvis/pi/compile-tool.mjs): no build, the clip file as
// it was, the same rows; a call that changed nothing and asked no look gets no picture; a look still draws. A change of
// the Studio's shapes, an edit or a new spec builds again.
import "./block-figure.mjs";
import assert from "node:assert/strict";
import { mkdtempSync, readFileSync, rmSync, statSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { createCompileTool } from "../../src/lowvis/pi/compile-tool.mjs";

const dir = mkdtempSync(join(tmpdir(), "lowvis-reuse-"));
try {
	const PARTS = [{ name: "deck", at: [0, 0.2, 0], size: [1.6, 0.04, 0.6] }, { name: "mast", at: [-0.9, 1.1, 0], size: [0.05, 0.6, 0.05] }];
	const tool = createCompileTool({ name: "reuse", outDir: join(dir, "out"), clipFile: join(dir, "clip.json"), variant: "studio", shapes: { cart: { h: 1, parts: PARTS } } });
	const scene = { frames: 120, characters: [{ id: "a", at: [0, 0], heading: 0 }], props: [{ id: "cart", size: [2, 1, 0.8], at: [3, 0.5, 2] }] };
	const spec = { a: [[0, "idle"], [20, "pose", { R: [0.3, 1.3, 0.4], over: 10 }], [70, "pose", { R: "rest", over: 10 }]] };
	const first = tool.call({ scene, spec }), bytes = readFileSync(tool.clipFile, "utf8"), when = statSync(tool.clipFile).mtimeMs;
	assert.equal(first.status, "ok", first.text);
	const partsBefore = structuredClone(tool.state.last.scene.props[0].parts);
	assert.ok(first.buildMs > 0 && first.reused === undefined && first.images.length > 0, "a first call builds and draws");

	const report = tool.call({ report: "Done.", missing: "none", install: true });
	assert.equal(report.status, "ok", report.text);
	assert.equal(report.reused, 1, "a report alone reuses the build of motion 1");
	assert.equal(report.buildMs, 0);
	assert.equal(report.images.length, 0, "no picture: nothing changed and no look was asked");
	assert.equal(report.report, "Done.", "the report is judged as before and taken");
	assert.match(report.text, /^motion 2: compiled, 120 frames = 5\.0 s at 24 fps, the clip of motion 1 \(same scene and spec as built, not built again\), clip valid$/m, report.text);
	assert.doesNotMatch(report.text, /^image \d/m, "no caption of a picture that was not sent");
	assert.equal(readFileSync(tool.clipFile, "utf8"), bytes, "the clip file is the one motion 1 wrote");
	assert.equal(statSync(tool.clipFile).mtimeMs, when, "and it was not written again");
	assert.deepEqual(report.rows, first.rows, "the rows are motion 1's");

	const again = tool.call({ scene, spec });
	assert.equal(again.reused, 1, "the same scene and spec sent again reuse it");
	assert.equal(again.images.length, 0);
	assert.match(again.text, /^spec: the same as the one the tool held$/m, again.text);
	// a scene whose text differs but builds the same (the scale a character has anyway): the answer says "as built"
	const written = tool.call({ scene: { ...scene, characters: [{ ...scene.characters[0], scale: 1 }] } });
	assert.equal(written.reused, 1, "a scene that builds as the last one did reuses it");
	assert.match(written.text, /^motion 4: compiled, .*\(same scene and spec as built, not built again\), clip valid$/m, written.text);
	assert.equal(tool.call({ scene }).reused, 1);

	const look = tool.call({ look: { frames: [0, 60], view: "side" } });
	assert.equal(look.reused, 1);
	assert.equal(look.images.length, 1, "a look is drawn");
	assert.match(look.text, /^image 1: your look, frames 0 60, view side/m, look.text);

	const bad = tool.call({ spec: { a: [[0, "fly"]] } });
	assert.equal(bad.status, "rejected", bad.text);
	const back = tool.call({ spec });
	assert.equal(back.reused, 1, "after a rejected call the last compile's scene and spec are reused");
	assert.equal(readFileSync(tool.clipFile, "utf8"), bytes);

	tool.setShapes({ cart: { h: 1, parts: PARTS.map(p => (p.name === "mast" ? { ...p, at: [-0.6, 1.1, 0] } : p)) } });
	const shaped = tool.call({ report: "Done." });
	assert.equal(shaped.status, "ok", shaped.text);
	assert.equal(shaped.reused, undefined, "the Studio's shapes changed: the key differs, the clip is built again");
	assert.ok(shaped.buildMs > 0 && shaped.images.length > 0, "built and drawn");
	assert.notDeepEqual(tool.state.last.scene.props[0].parts, partsBefore, "the compiled scene carries the new parts");

	const edited = tool.call({ edit: { a: [[20, "pose", { R: [0.25, 1.25, 0.45], over: 10 }]] } });
	assert.equal(edited.reused, undefined, "an edit builds");
	assert.ok(edited.buildMs > 0 && edited.images.length > 0);
	assert.notEqual(readFileSync(tool.clipFile, "utf8"), bytes, "the new clip is written");
	const after = tool.call({ report: "Done." });
	assert.equal(after.reused, edited.n, "a report after it reuses that build");
	assert.equal(after.images.length, 0);
	console.log("ok a call of the last compile's key reuses that build: no build, no file write, no picture without a look; shapes, edits and specs that change build again");
} finally {
	rmSync(dir, { recursive: true, force: true });
}
