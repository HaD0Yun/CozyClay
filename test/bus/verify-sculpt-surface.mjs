#!/usr/bin/env node
// The surface check object.sculpt answers after its box check: the see-through parts and the share of the outline seen
// through them only (on boxes, holes open, cutters applied), and each thin plate's tilt from level and the way its upper
// face looks. Only where it applies: a recipe with neither answers exactly as before.
import assert from "node:assert/strict";
import { objectsFixture } from "./objects-fixture.mjs";
import { normalizeSculptRecipe } from "../../src/kernel/sculpt-kernel.js";
import { sculptBuildReport, sculptSurfaceReport } from "../../src/kernel/sculpt-kernel.js";

let failures = 0;
async function check(name, fn) {
	try {
		await fn();
		console.log(`PASS ${name}`);
	} catch (error) {
		failures += 1;
		console.log(`FAIL ${name} - ${error.stack?.split("\n").slice(0, 3).join(" | ") ?? error.message}`);
	}
}
const recipe = (parts) => {
	const result = normalizeSculptRecipe({ parts });
	assert.equal(result.ok, true, result.error);
	return result.recipe;
};
const part = (id, shape, size, position, extra = {}) => ({ id, shape, size, position, ...extra });
const plateLine = (parts) => sculptSurfaceReport(recipe(parts)).replace(/^Surface check: Plates \(tilt from level, upper face toward\): /, "");

await check("no see-through part and no plate: no surface check", () => {
	assert.equal(sculptSurfaceReport(recipe([part("block", "box", [1, 1, 1], [0, 0.5, 0])])), "");
	assert.equal(sculptSurfaceReport(recipe([part("rod", "cylinder", [0.02, 1, 0.02], [0, 0.5, 0], { material: "metal" })])), "", "a rod is thin two ways: not a plate");
	assert.equal(sculptSurfaceReport(recipe([part("grass", "scatter", [1, 0.02, 1], [0, 0.01, 0], { item: "blade", count: 50 })])), "", "a scatter is items, not a plate");
});

await check("a see-through volume: every line through it meets glass only", () => {
	assert.equal(sculptSurfaceReport(recipe([part("pane", "box", [1, 1, 1], [0, 0.5, 0], { material: "glass" })])),
		"Surface check: see-through parts pane; outline seen through them only (boxes): front-back 100%, left-right 100%, top 100%, via pane.");
});

await check("a glass cabin between an opaque body and a roof: seen through from the sides, not from above", () => {
	const text = sculptSurfaceReport(recipe([
		part("body", "box", [2, 0.5, 1], [0, 0.25, 0], { material: "metal" }),
		part("cabin", "box", [1, 0.4, 0.98], [0, 0.7, 0], { material: "glass", color: "#2a3a46" }),
		part("roof", "box", [1, 0.02, 1], [0, 0.91, 0], { material: "metal" }),
	]));
	// front-back: cabin 1 x 0.4 of an outline of 2 x 0.5 + 1 x 0.42 = 28 %; left-right: 0.98 x 0.4 of 1 x 0.92 = 43 %
	assert.match(text, /^Surface check: see-through parts cabin; outline seen through them only \(boxes\): front-back 2[789]%, left-right 4[234]%, top 0%, via cabin\. Plates \(tilt from level, upper face toward\): roof 0° up\.$/, text);
});

await check("glass behind an opaque part is not seen through; a hole or a cutter opens it", () => {
	const behind = sculptSurfaceReport(recipe([part("wall", "box", [1, 1, 0.2], [0, 0.5, 0]), part("pane", "box", [0.5, 0.5, 0.01], [0, 0.5, 0.11], { material: "glass" })]));
	assert.match(behind, /front-back 0%, left-right 0%, top 0%\./, behind);
	const framed = sculptSurfaceReport(recipe([part("frame", "frame", [0.6, 0.8, 0.04], [0, 0.4, 0], { border: 0.05 }), part("pane", "box", [0.5, 0.7, 0.01], [0, 0.4, 0], { material: "glass" })]));
	assert.match(framed, /front-back 7\d%/, framed);
	const cut = sculptSurfaceReport(recipe([part("wall", "box", [2, 2, 0.2], [0, 1, 0]), part("hole", "box", [0.8, 0.8, 0.4], [0, 0.2, 0], { parent: "wall", op: "subtract" }), part("pane", "box", [0.8, 0.8, 0.01], [0, 1.2, 0], { material: "glass" })]));
	assert.match(cut, /front-back 1[56]%/, cut);
	// an extrude's hole off its centre opens only its own box: 0.2 x 0.2 of a 1 x 1 panel
	const square = [[-0.5, -0.5], [0.5, -0.5], [0.5, 0.5], [-0.5, 0.5]];
	const offHole = sculptSurfaceReport(recipe([part("panel", "extrude", [1, 1, 0.05], [0, 0.5, 0.2], { outline: square, holes: [[[0.2, 0.2], [0.4, 0.2], [0.4, 0.4], [0.2, 0.4]]] }), part("block", "box", [1, 1, 0.3], [0, 0.5, 0], { material: "glass" })]));
	assert.match(offHole, /front-back 4%/, offHole);
	// a ring cutter meets a line along x in two pieces; the block lies in the second one where the glass bar runs
	const ring = sculptSurfaceReport(recipe([
		part("block", "box", [0.15, 0.2, 0.9], [0.475, 0.5, 0.35], { material: "wood" }),
		part("ring", "frame", [1.2, 1.2, 0.4], [-0.475, 0, -0.35], { parent: "block", op: "subtract", border: 0.25, rotation: [90, 0, 0] }),
		part("bar", "box", [1.2, 0.2, 0.2], [0, 0.5, 0], { material: "glass" }),
	]));
	assert.match(ring, /left-right 50%/, ring);
});

await check("a plate says its tilt from level and where its upper face looks, in the object's frame", () => {
	const plate = (rotation) => part("p", "box", [0.5, 0.02, 0.4], [0, 0.5, 0], { rotation });
	assert.equal(plateLine([plate([0, 0, 0])]), "p 0° up.");
	assert.equal(plateLine([plate([180, 0, 0])]), "p 0° up.", "upside down is still level");
	assert.equal(plateLine([plate([0, 0, -35])]), "p 35° left.", "front +z, left +x");
	assert.equal(plateLine([plate([0, 0, 35])]), "p 35° right.");
	assert.equal(plateLine([plate([30, 0, 0])]), "p 30° front.", "a turn about x tips the top toward +z");
	assert.equal(plateLine([plate([90, 0, 0])]), "p 90° front/back.");
	assert.equal(plateLine([plate([-90, 0, 0])]), "p 90° front/back.", "an upright plate is named by its pair of faces, whatever the sign");
	assert.equal(plateLine([plate([0, 0, 90])]), "p 90° left/right.");
	assert.equal(plateLine([plate([0, 45, 90])]), "p 90° back-left/front-right.");
	assert.equal(plateLine([plate([-180, 90, 180])]), "p 0° up.");
	assert.equal(plateLine([part("p", "box", [0.5, 0.1, 0.5], [0, 0.5, 0])]), "p 0° up.", "a fifth of the next side is a plate");
	assert.equal(sculptSurfaceReport(recipe([part("p", "box", [0.5, 0.11, 0.5], [0, 0.5, 0])])), "", "past a fifth it is not");
});

await check("plates: mirrors folded, repeats that turn say so, largest first, at most four named", () => {
	assert.equal(plateLine([part("door", "box", [0.02, 0.8, 1], [0.5, 0.4, 0], { mirror: true })]), "door 90° left/right.");
	assert.equal(plateLine([part("blade", "box", [0.4, 0.01, 0.08], [0.25, 0.5, 0], { repeat: { count: 6, turn: [60, 0, 0], pivot: [0, 0.5, 0] } })]), "blade 0-60° varies.");
	assert.equal(plateLine([part("slat", "box", [0.4, 0.01, 0.08], [0, 0.5, 0], { repeat: { count: 4, step: [0, 0.1, 0] } })]), "slat 0° up.");
	assert.equal(plateLine([part("vane", "box", [0.5, 0.02, 0.3], [0.3, 0.5, 0], { rotation: [0, 0, 30], repeat: { count: 4, turn: [0, 90, 0], pivot: [0, 0.5, 0] } })]), "vane 30° toward 4 headings.", "one tilt, four ways");
	const many = plateLine(Array.from({ length: 6 }, (_, i) => part(`s${i}`, "box", [0.1 + i * 0.1, 0.01, 0.3], [i, 0.5, 0])));
	assert.equal(many, "s5 0° up, s4 0° up, s3 0° up, s2 0° up +2 more.");
});

await check("the surface check stays within its bound, names cut before anything else", () => {
	const parts = Array.from({ length: 12 }, (_, i) => part(`a-very-long-part-name-number-${String(i).padStart(2, "0")}`, "box", [0.3, 0.01, 0.3], [i * 0.31, 0.3, 0], { material: "glass", rotation: [i * 15, 0, 0] }));
	const text = sculptSurfaceReport(recipe(parts));
	assert.ok(text.length <= 279, `${text.length}`);
	assert.doesNotMatch(text, /…/);
	assert.equal(text, "Surface check: see-through parts a-very-long-part-name-number-00 +11 more; outline seen through them only (boxes): front-back 100%, left-right 100%, top 100%, via 12 parts. Plates (tilt from level, upper face toward): a-very-long-part-name-number-00 0° up +11 more.");
	assert.ok(sculptSurfaceReport(recipe(parts), 120).length <= 120);
});

await check("object.sculpt: the receipt keeps its 240 characters and adds the surface check only where it applies", () => {
	const f = objectsFixture();
	try {
		const plain = { parts: [part("post", "cylinder", [0.08, 1, 0.08], [0, 0.5, 0]), part("cap", "blob", [0.2, 0.2, 0.2], [0, 1, 0])] };
		const a = f.run("object.sculpt", { recipe: plain });
		assert.equal(a.ok, true, JSON.stringify(a));
		assert.doesNotMatch(a.summary, /Surface check/);
		assert.match(a.summary, /Box check: no floating, hidden or below-floor parts\. Spans .* m\.$/);
		const glassy = { parts: [part("base", "box", [1, 0.1, 0.6], [0, 0.05, 0], { material: "wood" }), part("case", "box", [0.96, 0.6, 0.56], [0, 0.4, 0], { material: "glass" })] };
		const b = f.run("object.sculpt", { recipe: glassy });
		assert.equal(b.ok, true, JSON.stringify(b));
		const surface = sculptSurfaceReport(recipe(glassy.parts));
		assert.ok(b.summary.endsWith(` ${surface}`), b.summary);
		assert.match(b.summary.slice(0, -surface.length - 1), /Box check: no floating, hidden or below-floor parts\. Spans .* m\.$/);
		assert.ok(b.summary.slice(0, -surface.length - 1).length <= 240);
		assert.ok(b.summary.length <= 520);
		assert.equal(sculptBuildReport(recipe(glassy.parts)).startsWith("Box check:"), true);
		const id = b.affectedIds[0];
		const patched = f.run("object.sculpt", { id, edits: [{ set: "case", material: "plastic" }] });
		assert.equal(patched.ok, true, JSON.stringify(patched));
		assert.doesNotMatch(patched.summary, /see-through/);
		assert.match(patched.summary, /Surface check: Plates \(tilt from level, upper face toward\): base 0° up\.$/);
	} finally {
		f.dispose();
	}
});

if (failures) {
	console.log(`${failures} failed`);
	process.exit(1);
}
console.log("all sculpt surface checks PASS");
