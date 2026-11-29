#!/usr/bin/env node
// A change to one part of a motion is told as that part (src/lowvis/pi/span.mjs, told.mjs, compile-tool.mjs):
//  - The frames on which every body and prop is byte-equal to the compile before are read from the two clip files and
//    said in one line; a clip of another frame count or other bodies or props is not compared.
//  - A row whose text is the one it had and whose frames are byte-equal there for what it names is counted, not listed;
//    a row there whose value changed is listed (rule 6); a row of a body the change did not touch is counted; a look
//    with frames lists the counted rows of its frames.
//  - The overview after such a change draws the changed stretch; the first compile of a tool seeded with a kept motion
//    is compared with that motion compiled, and none of that motion's rows goes untold as "the same"; a first call that
//    changes nothing of it is a first compile as any other; the kept motion's compile is no compile of the run.
//  - A whole spec sent again says how it differs from what the tool held, a scene that it is the held one.
//  - The row bound is 20 up to 10 s and 20 more for every 10 s.
import "./block-figure.mjs";
import assert from "node:assert/strict";
import { mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { boundaryFrames, createCompileTool } from "../../src/lowvis/pi/compile-tool.mjs";
import { allSame, clipDiff, specDiff, spanText } from "../../src/lowvis/pi/span.mjs";
import { checkLines, rowBound, streakOf } from "../../src/lowvis/pi/told.mjs";

const dir = mkdtempSync(join(tmpdir(), "lowvis-span-"));
let n = 0;
const make = kept => { const k = ++n; return createCompileTool({ name: `span${k}`, outDir: join(dir, `out${k}`), clipFile: join(dir, `clip${k}.json`), variant: "studio", off: ["balance"], kept }); };
const clip = tool => JSON.parse(readFileSync(tool.clipFile, "utf8"));
try {
	const scene = { frames: 240, characters: [{ id: "a", at: [0, 0], heading: 0 }, { id: "b", at: [2, 0], heading: 0 }], props: [{ id: "post", size: [0.2, 1.2, 0.2], at: [2, 0.6, 1.5] }] };
	const spec = { a: [[0, "idle"], [20, "pose", { R: [0.3, 1.3, 0.4], over: 10 }], [60, "pose", { R: "rest", over: 10 }], [150, "pose", { L: [-0.3, 1.3, 0.4], over: 10 }], [200, "pose", { L: "rest", over: 10 }]], b: [[0, "idle"], [10, "walk", { to: [2, 2.5] }]] };
	{ // the two clips, a late change of a
		const tool = make(), first = tool.call({ scene, spec });
		assert.equal(first.status, "ok", first.text);
		assert.equal(first.unchanged, null, "a first compile has nothing to compare with");
		const before = clip(tool), second = tool.call({ edit: { a: [[150, "pose", { L: [-0.2, 1.1, 0.4], over: 10 }]] } }), after = clip(tool);
		const diff = clipDiff(before, after);
		assert.equal(diff.changed[0][0], 151, "the frames up to the changed key are byte-equal");
		assert.deepEqual(Object.keys(diff.by), ["a"], "b did not change");
		for (let f = 0; f < 151; f++) assert.deepEqual(after.characters[0].pos.slice(f * 51, f * 51 + 51), before.characters[0].pos.slice(f * 51, f * 51 + 51));
		assert.deepEqual(second.unchanged.changed, diff.changed);
		assert.match(second.text, new RegExp(`^unchanged: f0-150(, f\\d+-239)?, byte-equal to the previous compile; changed: a f151-\\d+$`, "m"), second.text);
		assert.match(second.text, /^image 1: overview of the changed stretch f151-\d+, frames 151 /m);
		assert.equal(clipDiff(before, { ...after, frameCount: 241 }), null, "another frame count: not compared");
		assert.equal(clipDiff(before, { ...after, props: [] }), null, "other props: not compared");
		assert.equal(spanText({ ...diff, same: 0 }), "", "every frame changed: no line");
		assert.equal(spanText({ ...diff, changed: [], by: {}, same: 240 }), "unchanged: every frame, byte-equal to the previous compile");
		assert.ok(allSame(diff, 0, 150) && !allSame(diff, 100, 160) && allSame(diff, 100, 239, ["b"]), "frames of a named body: its own runs");
	}
	{ // which rows are counted and which listed, on rows written here
		const row = (key, who, value, a, b) => ({ key, label: key, short: key.split(":")[0], value, unit: "mm", frame: a, who, worse: 1, spans: [{ a, b, value }], span: { a, b, value } });
		const prev = [row("reach:a:1", "a", 40, 10, 30), row("reach:b:1", "b", 50, 100, 140), row("reach:a:2", "a", 60, 150, 170)];
		const diff = { frames: 240, changed: [[151, 180]], by: { a: [[151, 180]] }, same: 210, ids: ["a", "b"] };
		const now = [row("reach:a:1", "a", 47, 10, 30), row("reach:b:1", "b", 50, 100, 140), row("reach:a:2", "a", 60, 150, 170)];
		const got = checkLines(now, prev, streakOf(now, null).counts, { diff, frames: 240 });
		assert.deepEqual(got.lines.filter(l => l.startsWith("- ")).map(l => l.split(":")[0] + ":" + l.split(":")[1]), ["- reach:a", "- reach:a"], got.lines.join("\n"));
		assert.ok(got.lines.some(l => /^- reach:a:1: 47\.0 mm .*\[was 40\.0/.test(l)), "a row in the byte-equal frames whose value changed is listed (rule 6)");
		assert.ok(got.lines.some(l => /^- reach:a:2: 60\.0 mm .*\[same\]$/.test(l)), "a row in the changed frames is listed, though the same");
		// the writer was told the row before (memo.seen: the rows an answer has listed): counted, "not listed again"
		const told1 = { seen: new Set(), way: false }; checkLines(prev, null, streakOf(prev, null).counts, { frames: 240, memo: told1 });
		assert.equal(checkLines(now, prev, streakOf(now, null).counts, { diff, frames: 240, memo: told1 }).lines.at(-1), "as in the previous compile, where what they name is byte-equal, not listed again: reach x1 up to 50.0 mm", "b's row is counted");
		// no answer of the run has listed it (a fresh memo): counted, with the way to see it
		const WAY = "; a call that only looks, with frames, lists the rows no answer has listed, from its first to its last frame";
		assert.equal(got.lines.at(-1), `as in the previous compile, where what they name is byte-equal, not listed: reach x1 up to 50.0 mm${WAY}`);
		assert.deepEqual(got.told.map(t => [t.key, !!t.quiet]), [["reach:a:1", false], ["reach:a:2", false], ["reach:b:1", true]], "the record keeps the counted row");
		assert.equal(checkLines(now, prev, streakOf(now, null).counts, { frames: 240 }).lines.filter(l => l.startsWith("- ")).length, 3, "no diff: every row listed, as before");
		const onlyB = [prev[1], row("reach:a:3", "a", 70, 150, 170)].slice(0, 1), one = checkLines(onlyB, [prev[1], prev[2]], streakOf(onlyB, null).counts, { diff, frames: 240 });
		assert.deepEqual(one.lines, [`checks: as in the previous compile, where what they name is byte-equal, not listed: reach x1 up to 50.0 mm${WAY}`], "a row repaired and the rest unchanged: one line");
		// that way: a call that only looks, over the row's frames, lists it, once
		const memo = { seen: new Set(), way: false };
		assert.deepEqual(checkLines(now, now, streakOf(now, null).counts, { frames: 240, look: [0, 20], hushed: got.hushed, memo }).lines, ["checks: every number is the same as in the previous compile"], "a look of other frames lists none");
		assert.deepEqual(checkLines(now, now, streakOf(now, null).counts, { frames: 240, look: [90, 120], hushed: got.hushed, memo }).lines, ["checks: every number is the same as in the previous compile", "rows no answer has listed, at f90-120:", "- reach:b:1: 50.0 mm @f100 b"]);
		assert.equal(checkLines(now, now, streakOf(now, null).counts, { frames: 240, look: [90, 120], hushed: got.hushed, memo }).lines.length, 1, "an answer has listed it now");
		// against a compile this writer was told nothing of (the kept motion's): rows that are the same are still listed or counted, never "the same" alone
		const kept = checkLines(prev, prev, streakOf(prev, null).counts, { diff: { ...diff, changed: [], by: {}, same: 240 }, frames: 240, unseen: true, against: "the motion you started from (the kept scene and spec, compiled)" });
		assert.deepEqual(kept.lines, [`checks: as in the motion you started from (the kept scene and spec, compiled), where what they name is byte-equal, not listed: reach x3 up to 60.0 mm${WAY}`]);
		const part = checkLines(prev, prev, streakOf(prev, null).counts, { diff, frames: 240, unseen: true, against: "the motion you started from (the kept scene and spec, compiled)" });
		assert.deepEqual(part.lines, ["checks, each at its worst frame; [was ..] is the motion you started from (the kept scene and spec, compiled):", "- reach:a:2: 60.0 mm @f150 a [same]", `as in the motion you started from, where what they name is byte-equal, not listed: reach x2 up to 50.0 mm${WAY}`], "the kept motion is named in full once");
		assert.equal(checkLines(prev, prev, streakOf(prev, null).counts, { frames: 240, unseen: true }).lines.filter(l => l.startsWith("- ")).length, 3, "not comparable: every row listed");
		// a key two rows share (the place rows of one prop): each is compared with the row of its own frame, not with the last of that key
		const place = (value, f) => ({ ...row("place:box", undefined, value, f, f), spans: undefined, span: undefined }), twice = [place(30, 20), place(55, 160)], both = checkLines(twice, [place(30, 20), place(80, 160)], streakOf(twice, null).counts, { diff, frames: 240, memo: { seen: new Set(), way: true } });
		assert.deepEqual(both.lines.slice(1), ["- place:box: 55.0 mm @f160 [was 80.0]", "as in the previous compile, where what they name is byte-equal, not listed: place x1 up to 30.0 mm"], both.lines.join("\n"));
		assert.match(checkLines([place(30, 20), place(55, 170)], [place(30, 20), place(80, 160)], streakOf(twice, null).counts, { frames: 240 }).lines[2], /^- place:box: 55\.0 mm @f170 \[new\]$/, "a row of another frame is a new one");
	}
	{ // a kept motion: its compile is the one the first change is compared with
		const kept = make({ scene, spec }), r = kept.call({ edit: { a: [[200, "pose", { L: "rest", over: 14 }]] } });
		assert.equal(r.status, "ok", r.text);
		assert.match(r.text, /^unchanged: f0-200(, f\d+-239)?, byte-equal to the motion you started from \(the kept scene and spec, compiled\); changed: a f201-\d+$/m, r.text);
		assert.equal(kept.state.compiles, 1, "the kept motion's compile is not counted");
		const looked = make({ scene, spec }), seen = looked.call({});
		assert.equal(seen.unchanged, null, "a first call that sends nothing compiles the kept motion once and compares with nothing");
		assert.doesNotMatch(seen.text, /\[was |\[same\]|\[new\]/, "and has no marks");
		const refused = make({ scene, spec }), bad = refused.call({ edit: { a: [[999, "pose", null]] } });
		assert.doesNotMatch(bad.text, /The last compiled clip is unchanged/, "the kept motion compiled for comparison is no clip the writer made");
		assert.equal(refused.state.last, null, "nor the run's last compile: a run that ends here has compiled no motion (harness.mjs final)");
		const after = refused.call({ edit: { a: [[200, "pose", { L: "rest", over: 14 }]] } });
		assert.match(after.text, /^unchanged: f0-200(, f\d+-239)?, byte-equal to the motion you started from /m, "a refused call first: the next one is still compared with the kept motion");
		// a first call that changes nothing of the kept motion (the scene sent again) is a first compile: every row, no marks, the whole overview
		const fresh = make(), whole = fresh.call({ scene, spec }), resent = make({ scene, spec }), first = resent.call({ scene: structuredClone(scene) });
		const rowsOf = t => t.split("\n").filter(l => l.startsWith("- "));
		assert.ok(rowsOf(whole.text).length > 0); assert.deepEqual(rowsOf(first.text), rowsOf(whole.text), "the rows of the kept motion, as a first compile tells them");
		assert.equal(first.unchanged, null); assert.equal(first.images.length, whole.images.length); assert.match(first.text, /^scene: the same as the one the tool held$/m);
		// an edit that changes no printed number: the kept motion's rows are counted, each listed by a look over its frames
		const blend = make({ scene, spec }), eased = blend.call({ edit: { a: [[60, "pose", { R: "rest", over: 11 }]] } });
		assert.doesNotMatch(eased.text, /every number is the same/, eased.text);
		assert.match(eased.text, /^checks: as in the motion you started from, where what they name is byte-equal, not listed: .*; a call that only looks, with frames, lists the rows no answer has listed, from its first to its last frame$/m, eased.text);
		const seenAll = blend.call({ look: { frames: [0, 239] } }), counted = eased.told.filter(t => t.quiet).length;
		assert.ok(counted > 0); assert.equal(rowsOf((seenAll.text.split("rows no answer has listed, at f0-239:\n")[1] ?? "").split(/\n(?!- )/)[0]).length, counted, seenAll.text);
		assert.doesNotMatch(blend.call({ look: { frames: [0, 239] } }).text, /rows no answer has listed/, "listed once");
		// a run from a kept motion: each later compile also says what the run has changed of that motion in all, read from the clips
		const long = make({ scene, spec }), one = long.call({ edit: { a: [[200, "pose", { L: "rest", over: 14 }]] } });
		assert.deepEqual(one.sinceKept, { same: one.unchanged.same, changed: one.unchanged.changed, by: one.unchanged.by }, "the first compile's comparison is with the kept motion");
		const two = long.call({ edit: { a: [[60, "pose", { R: "rest", over: 12 }]] } }), keptClip = clip(resent), nowClip = clip(long), both = clipDiff(keptClip, nowClip);
		assert.match(two.text, /^unchanged: f0-60, f\d+-239, byte-equal to the previous compile; changed: a f61-\d+$/m, two.text);
		assert.match(two.text, /^unchanged: f0-60, f\d+-200(, f\d+-239)?, byte-equal to the motion you started from; changed: a f61-\d+ f201-\d+$/m, two.text);
		assert.deepEqual(two.sinceKept.changed, both.changed, "as the two clip files differ");
		assert.equal(two.unchanged.against, "previous");
		const back = long.call({ edit: { a: [[200, "pose", { L: "rest", over: 10 }], [60, "pose", { R: "rest", over: 10 }]] } });
		assert.match(back.text, /^unchanged: every frame, byte-equal to the motion you started from$/m, "both edits taken back");
		assert.equal(make().call({ scene, spec }).sinceKept, null, "a first request has no motion it started from");
		const seenFirst = make({ scene, spec }); seenFirst.call({ look: { view: "side" } });
		const next = seenFirst.call({ edit: { a: [[200, "pose", { L: "rest", over: 14 }]] } });
		assert.deepEqual(next.sinceKept.changed, next.unchanged.changed, "a look first: that compile is the kept motion's");
		assert.equal(next.text.split("\n").filter(l => l.startsWith("unchanged: ")).length, 1, "the two comparisons are one: said once");
		// in a run of its own compiles a row the writer was told and did not touch is "not listed again", with no more words
		const own = make(); own.call({ scene, spec });
		const second = own.call({ edit: { a: [[150, "pose", { L: [-0.2, 1.1, 0.4], over: 10 }]] } });
		assert.match(second.text, /^as in the previous compile, where what they name is byte-equal, not listed again: [^;]*$/m, second.text);
	}
	{ // a whole spec and a scene sent again
		const tool = make();
		tool.call({ scene, spec });
		const again = structuredClone(spec); again.a[1][2].over = 12;
		const r = tool.call({ scene, spec: again });
		assert.match(r.text, /^scene: the same as the one the tool held$/m);
		assert.match(r.text, /^spec: as sent, 1 of its actions differ from the spec the tool held \(1 replaced, 0 added, 0 removed: a 1\); 6 the same$/m, r.text);
		assert.match(tool.call({ spec: structuredClone(again) }).text, /^spec: the same as the one the tool held$/m);
		assert.doesNotMatch(tool.call({ scene: { ...scene, props: [{ ...scene.props[0], at: [2, 0.6, 1.8] }] } }).text, /^scene: /m, "a scene that differs is the writer's own change: no line");
		assert.deepEqual(specDiff({ a: [[0, "idle"], [5, "pose", {}], [5, "pose", { x: 1 }]] }, { a: [[0, "idle"], [5, "pose", { x: 2 }]], b: [[0, "idle"]] }), { replaced: 1, added: 1, removed: 1, same: 1, by: { a: 2, b: 1 } });
	}
	{ // what the two clips are compared in: every list written by frame, and what a body or prop is apart from its frames
		const F = 4, body = (id, extra = {}) => ({ id, pos: Array(F * 51).fill(0), quat: Array(F * 68).fill(0), ...extra }), prop = (id, extra = {}) => ({ id, size: [1, 1, 1], pos: Array(F * 3).fill(0), quat: Array(F * 4).fill(0), by: Array.from({ length: F }, () => ["a"]), ...extra });
		const clipOf = (characters, props, lines) => ({ frameCount: F, joints: Array(17).fill("j"), characters, props, ...(lines ? { lines } : {}) }), base = clipOf([body("a")], [prop("box")]);
		assert.deepEqual(clipDiff(base, clipOf([body("a")], [prop("box", { by: [["a"], [], ["a"], ["a"]] })])).by, { box: [[1, 1]] }, "who carries a prop on a frame is of that frame");
		assert.deepEqual(clipDiff(base, clipOf([body("a")], [prop("box", { shown: [1, 1, 0, 0] })])).by, { box: [[0, 3]] }, "a list one clip lacks: every frame");
		assert.equal(clipDiff(base, clipOf([body("a", { tint: "#336699" })], [prop("box")])), null, "another tint: not compared");
		assert.equal(clipDiff(base, clipOf([body("a", { scale: 1.2 })], [prop("box")])), null, "another scale: not compared");
		assert.equal(clipDiff(base, clipOf([body("a")], [prop("box", { size: [1, 2, 1] })])), null, "another size: not compared");
		assert.deepEqual(clipDiff(base, clipOf([body("a")], [{ ...prop("box"), pos: [0, 0, 0], quat: [0, 0, 0, 1], by: [["a"]] }])).changed, [[0, 3]], "a prop that stands still in one clip: every frame");
		const line = points => ({ id: "rope", length: 2, thick: 0.02, segments: 1, points, by: Array.from({ length: F }, () => []) });
		assert.deepEqual(clipDiff(clipOf([body("a")], [], [line(Array(F * 6).fill(0))]), clipOf([body("a")], [], [line(Array(F * 6).fill(0).map((v, i) => (i === 13 ? 1 : v)))])).by, { rope: [[2, 2]] }, "a line's points, by frame");
		// the line is bounded: many stretches are told as the longest of them and their sum, many stretches of one id as its span, many ids as a count
		const cuts = Array.from({ length: 11 }, (_, k) => [10 + k * 20, 12 + k * 20 + (k === 3 ? 5 : 0)]), many = { frames: 240, changed: cuts, by: Object.fromEntries(["a", "b", "p1", "p2", "p3", "p4", "p5", "p6"].map(id => [id, id === "a" ? cuts : [[10, 12]]])), same: 240 - cuts.reduce((n, [x, y]) => n + y - x + 1, 0) };
		assert.equal(spanText(many), "unchanged: f13-29, f33-49, f53-69, f93-109, f113-129, f133-149, f153-169, f213-239 (the 8 longest of 12 stretches, 202 frames in all), byte-equal to the previous compile; changed: a f10-212 in 11 stretches; b f10-12; p1 f10-12; p2 f10-12; p3 f10-12; p4 f10-12; and 2 more");
		assert.deepEqual(boundaryFrames({ a: [[3, "pose", {}]] }, 240, 8, 239, 239), [239], "a changed stretch of one frame is drawn as that frame");
		assert.deepEqual(boundaryFrames({ a: [[3, "pose", {}]] }, 240, 8, 100, 101), [100, 101]);
	}
	assert.deepEqual([120, 240, 480, 720, 1440].map(rowBound), [20, 20, 40, 60, 120], "the row bound");
	console.log("PASS verify-span");
} finally {
	rmSync(dir, { recursive: true, force: true });
}
