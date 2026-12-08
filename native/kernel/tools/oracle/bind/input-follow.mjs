#!/usr/bin/env node
// Whether the page's stores follow the kernel viewport's edits: replay-switch.mjs writes, per case, the page's own
// state (page/, the stores through __cozyclayProject.export and __sceneHistory) and the session's (kernel/). Counts
// the steps where the page's document equals the session's (compare.mjs's sameness), and the cursor the canvas showed
// against a reference run (js-a), step by step.
//   node input-follow.mjs <replay out> <js-a>
import { readdirSync, readFileSync, existsSync } from "node:fs";
import { join } from "node:path";
import { diff } from "../screen/compare.mjs";

const [out, ref] = process.argv.slice(2);
// the stage's `kernel` block is the scene kernel's journal of the page (saved names), not a viewport edit: left out
const bare = (doc) => (doc?.scene?.stage?.kernel === undefined ? doc : { ...doc, scene: { ...doc.scene, stage: Object.fromEntries(Object.entries(doc.scene.stage).filter(([k]) => k !== "kernel")) } });
const docs = (o) => { let last = null; return o.steps.map(s => bare(s.state.doc === "same" ? last : (last = s.state.doc))); };
let steps = 0, docSame = 0, cursorSame = 0, cursorSteps = 0, cases = 0, casesDoc = 0, casesCursor = 0;
const firsts = [], differ = [];
for (const name of readdirSync(join(out, "kernel")).filter(n => n.endsWith(".json")).sort()) {
	const k = JSON.parse(readFileSync(join(out, "kernel", name))), p = JSON.parse(readFileSync(join(out, "page", name)));
	const kd = docs(k), pd = docs(p);
	let allDoc = true, allCursor = true;
	cases++;
	kd.forEach((d, i) => { steps++; const r = diff(pd[i], d); if (!r) docSame++; else { allDoc = false; if (firsts.length < 12) firsts.push(`${name} step ${i} ${k.steps[i].gesture.kind}: ${r.path}`); } });
	if (ref && existsSync(join(ref, name))) {
		const a = JSON.parse(readFileSync(join(ref, name)));
		a.steps.forEach((s, i) => { cursorSteps++; if (s.state.cursor === k.steps[i]?.state.cursor) cursorSame++; else allCursor = false; });
	}
	if (allDoc) casesDoc++; else differ.push(name.replace(/\.json$/, ""));
	if (allCursor) casesCursor++;
}
console.log(`cases ${cases}: page document = session document in ${casesDoc} cases, ${docSame}/${steps} steps; cursor = reference in ${casesCursor} cases, ${cursorSame}/${cursorSteps} steps`);
for (const f of firsts) console.log(`  ${f}`);
if (differ.length) console.log(`differ: ${differ.join(" ")}`);
