#!/usr/bin/env node
// The offender search of a rejected compile (src/lowvis/pi/compile-tool.mjs offender): the actions the engine error names
// are tried first; the search is bounded in time and builds, and the answer says what it did not try.
import assert from "node:assert/strict";
import { mkdtempSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { createCompileTool } from "../../src/lowvis/pi/compile-tool.mjs";

const TMP = mkdtempSync(join(tmpdir(), "offender-"));
let k = 0;
const tool = () => { const n = k++; return createCompileTool({ name: "offender", outDir: join(TMP, `out-${n}`), clipFile: join(TMP, `clip-${n}.json`), variant: "studio" }); };
const scene = frames => ({ frames, characters: [{ id: "a", at: [0, 0], heading: 0 }, { id: "b", at: [2, 0], heading: 180 }], props: [{ id: "crate", size: [0.5, 0.4, 0.4], at: [1.5, 0.2, 2] }, { id: "cart", size: [1, 0.6, 0.6], at: [-1.5, 0.3, -1], parts: [{ name: "deck", at: [0, 0.25, 0], size: [1, 0.1, 0.6] }] }] });
const spots = [[1, 1], [-1, 1.5], [0.5, -1], [-1.2, -0.3]];
/** Both characters: every 30 frames a walk, a turn, an idle, a run, in turn. */
const plain = frames => { const spec = { a: [[0, "idle"]], b: [[0, "idle"]] }; for (const id of ["a", "b"]) for (let f = 20, i = id === "b" ? 2 : 0; f < frames - 20; f += 30, i++) { const s = spots[i % 4], kind = i % 4; spec[id].push(kind === 0 ? [f, "walk", { to: s }] : kind === 1 ? [f, "turn", { heading: (i * 47) % 360 }] : kind === 2 ? [f, "idle"] : [f, "run", { to: [-s[0], s[1]] }]); } return spec; };
// The time a rejected call may take: the search's own limit (3 s) and ten builds of the plain spec as timed here, on this
// machine under its load now. Outside the limit are three builds (the call's own failed build, the search's build of the
// whole spec, one build begun before the limit); the rest is room for a load that changes while the test runs. A search
// with no limit builds the spec once per action (97 here).
const within = frames => 3000 + 10 * tool().call({ scene: scene(frames), spec: plain(frames) }).buildMs;
const rejected = (frames, spec) => { const t = tool(); t.call({ scene: scene(frames), spec: { a: [[0, "idle"]] } }); const t0 = performance.now(), r = t.call({ spec }); assert.equal(r.status, "rejected", r.text); return { text: r.text, ms: performance.now() - t0 }; };

{ // a small spec: the action the error names, and how many of the others were tried
	const r = rejected(96, { a: [[0, "idle"], [10, "walk", { to: { on: "ghost" } }], [60, "turn", { heading: 90 }]] });
	assert.match(r.text, /offending action \(the spec compiles without it\): a\[1\] = \[10,"walk",\{"to":\{"on":"ghost"\}\}\]; the spec was built without each of 1 of the 3 actions, those the error's text or file names first; the other 2 were not tried/);
}
{ // two bad actions: no single one is the cause; the first in frame order
	const r = rejected(120, { a: [[0, "idle"], [10, "hold", { prop: "ghost" }], [40, "walk", { to: [1, 1] }], [70, "hold", { prop: "ghost" }]] });
	assert.match(r.text, /first offending action in frame order \(the actions before it compile; later ones may fail the same way\): a\[1\] = \[10,"hold",\{"prop":"ghost"\}\]$/m);
}
{ // more actions than the limit has builds, two bad actions, and the error names the later one: the builds kept for the frame-order search name the earlier
	const spec = { a: [[0, "idle"]], b: [[0, "idle"]] };
	for (const id of ["a", "b"]) for (let f = 4, i = id === "b" ? 1 : 0; f < 232; f += 6, i++) spec[id].push(i % 2 ? [f, "turn", { heading: (i * 47) % 360 }] : [f, "idle"]);
	spec.a.splice(12, 0, [65, "pose", { L: { joint: "Nose", of: "b" } }]); spec.b.splice(28, 0, [162, "lie", {}]);
	const r = rejected(240, spec), line = r.text.split("\n").find(l => /offend/.test(l));
	assert.match(r.text, /^engine error: .* b lie at frame 162: /m);
	if (r.ms < 2500) assert.match(line, /^first offending action in frame order \([^)]*\): a\[12\] = \[65,"pose",\{"L":\{"joint":"Nose","of":"b"\}\}\]; the spec was built without each of \d+ of the 80 actions; the other \d+ were not tried, to keep the search within its limit \(3 s or 60 builds\)$/); // under 2.5 s only the count of builds can have ended it
	console.log(`PASS offender: 80 actions, two bad (${Math.round(r.ms)} ms): ${line.slice(0, 90)}`);
}
{ // a long spec whose error is thrown late in the build: found among the actions the error names, in a few builds
	const spec = plain(1440), f = spec.a[40][0] + 1;
	spec.a.splice(41, 0, [f, "hold", { prop: "ghost" }]);
	const most = within(1440), r = rejected(1440, spec);
	// where two builds of this spec do not fit in the limit, the frame-order search names the same action instead
	const shown = `a\\[41\\] = \\[${f},"hold",\\{"prop":"ghost"\\}\\]`;
	assert.match(r.text, new RegExp(`^(offending action \\(the spec compiles without it\\): ${shown}; the spec was built without each of 1 of the 97 actions, those the error's text or file names first; the other 96 were not tried|first offending action in frame order \\([^)]*\\): ${shown}; the spec was built without each of 0 of the 97 actions; the other 97 were not tried, to keep the search within its limit \\(3 s or 60 builds\\))$`, "m"));
	assert.ok(r.ms < most, `the rejected call took ${Math.round(r.ms)} ms, over ${Math.round(most)} ms`);
	console.log(`PASS offender: named action first (${Math.round(r.ms)} ms for 97 actions of 1440 frames)`);
}
{ // a long spec with two bad actions: bounded; either the frame-order answer or the limit, said
	const spec = plain(1440);
	spec.a.splice(15, 0, [spec.a[14][0] + 1, "hold", { prop: "ghost" }]); spec.a.splice(35, 0, [spec.a[34][0] + 1, "hold", { prop: "ghost" }]);
	const most = within(1440), r = rejected(1440, spec), line = r.text.split("\n").find(l => /offend/.test(l));
	assert.ok(r.ms < most, `the rejected call took ${Math.round(r.ms)} ms, over ${Math.round(most)} ms`);
	assert.match(line, /^(first offending action in frame order .*: a\[15\] = |offending action: not found; (in frame order the first \d+ actions compile and the first \d+ do not; )?the search stopped at its limit \(3 s or 60 builds\))/);
	if (/were not tried/.test(line)) assert.match(line, /the spec was built without each of \d+ of the 98 actions(, those the error's text or file names first)?; the other \d+ were not tried(, to keep the search within its limit( \(3 s or 60 builds\))?)?$/);
	console.log(`PASS offender: two bad actions bounded (${Math.round(r.ms)} ms): ${line.slice(0, 90)}`);
}
