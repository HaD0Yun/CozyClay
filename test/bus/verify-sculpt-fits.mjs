#!/usr/bin/env node
// object.sculpt's arithmetic on request (src/commands/object-sculpt.js SCULPT_FITS), through the real bus:
//  - inMetres: a recipe sent to an object whose scale is not 1 is drawn in metres: the scale is set to 1 and the summary
//    says so; without it the scale stays and the summary says the recipe is drawn times it (a re-sculpt) or that the
//    scale was kept (an object sculpted in place);
//  - stand: every top-level part moves by one amount so the lowest drawn point is y 0 (sculptBounds), said with the
//    amount; nothing is said when nothing moved; a move the recipe cannot take is said and the recipe stays;
//  - a call that leaves both out lands as before: no clause, the scale kept, the parts where they were sent;
//  - a part taken in another form than sent (a 2-point or top-to-bottom lathe profile) is named in a PART_READ warning,
//    by a recipe and by an edit; a torus whose tube is not thinner than its ring is left out as before (PART_REFUSED);
//  - one undo puts the object back.
import assert from "node:assert/strict";
import { objectsFixture } from "./objects-fixture.mjs";
import { createSceneObject } from "../../src/kernel/doc-store.js";
import { sculptBounds } from "../../src/kernel/sculpt-kernel.js";

const box = (id, size, position, more = {}) => ({ id, shape: "box", size, position, ...more });
const table = lift => ({ version: 1, parts: [box("top", [1, 0.4, 1], [0, 0.5 + lift, 0]), box("leg", [0.1, 0.3, 0.1], [0.4, -0.35, 0.4], { parent: "top", mirror: true })] });
const turned = lift => ({ version: 1, parts: [box("a", [1, 0.2, 0.4], [0, 0.6 + lift, 0], { rotation: [0, 0, 37] }), box("b", [0.3, 0.3, 0.3], [0.2, 0.15 + lift, 0])] });
// one fixture: a cube of each scale per case, taken in turn
const SCALES = [0.5, 1.6], PER = 64, all = objectsFixture(SCALES.flatMap(scale => Array.from({ length: PER }, (_, i) => ({ ...createSceneObject("cube"), id: `cube-${scale}-${i}`, scaleX: scale, scaleZ: scale })))), taken = {};
const cube = scale => { const id = `cube-${scale}-${(taken[scale] = (taken[scale] ?? -1) + 1)}`; return { id, run: (name, args, origin) => all.run(name, args.id === "cube" ? { ...args, id } : args, origin), objects: all.objects, dispose() {} }; };
const row = f => f.objects.read().find(o => o.id === f.id);
const lowest = f => sculptBounds(row(f).recipe).min[1];

for (const scale of [0.5, 1.6]) for (const lift of [0, 0.2, -0.1, 1 / 3]) for (const make of [table, turned]) {
	// neither key: as before
	{
		const f = cube(scale), r = f.run("object.sculpt", { id: "cube", recipe: make(lift) }, "agent");
		assert.equal(r.ok, true, JSON.stringify(r));
		assert.deepEqual([row(f).scaleX, row(f).scaleZ], [scale, scale]);
		assert.doesNotMatch(r.summary, /Stand|set to 1/);
		assert.match(r.summary, new RegExp(`scale ${scale}×1×${scale}, parent and path kept`));
		assert.ok(Math.abs(lowest(f) - lift) < 0.001, `the parts stay where they were sent (${lowest(f)} for ${lift})`);
		f.dispose();
	}
	// inMetres
	{
		const f = cube(scale), r = f.run("object.sculpt", { id: "cube", recipe: make(lift), inMetres: true }, "agent");
		assert.deepEqual([row(f).scaleX, row(f).scaleY, row(f).scaleZ], [1, 1, 1]);
		assert.ok(r.summary.includes(`Scale ${scale}×1×${scale} set to 1: the recipe is in metres.`), r.summary);
		assert.equal(f.run("edit.undo", { receiptId: r.receiptId }, "agent").status, "undone");
		assert.deepEqual([row(f).renderer, row(f).scaleX], ["cube", scale], "one undo puts the cube and its scale back");
		f.dispose();
	}
	// stand, alone and with inMetres
	for (const inMetres of [false, true]) {
		const f = cube(scale), r = f.run("object.sculpt", { id: "cube", recipe: make(lift), stand: true, ...(inMetres ? { inMetres } : {}) }, "agent");
		assert.equal(r.ok, true, JSON.stringify(r));
		assert.ok(Math.abs(lowest(f)) < 1e-9, `the lowest point is the base (${lowest(f)})`);
		const said = /Stand: parts moved (down|up) ([\d.]+) m\./.exec(r.summary);
		if (Math.abs(lift) < 1e-9) assert.equal(said, null, "nothing moved, nothing said");
		else {
			assert.ok(said, r.summary);
			assert.equal(said[1], lift > 0 ? "down" : "up");
			assert.ok(Math.abs(Number(said[2]) - Math.abs(lift)) < 0.001, `${said[2]} m for a recipe sent ${lift} m off the base`);
		}
		assert.doesNotMatch(r.summary, /lowest point is|below the floor/, "the box check finds it standing");
		f.dispose();
	}
}
console.log("PASS inMetres sets the scale to 1 and says so; stand puts the lowest point on the base and says by how much; neither: as before");

// a re-sculpt of a scaled sculpt, and edits: the scale that multiplies the recipe is said; inMetres needs a recipe
{
	const f = cube(1.6);
	f.run("object.sculpt", { id: "cube", recipe: table(0) }, "agent");
	const again = f.run("object.sculpt", { id: "cube", recipe: table(0) }, "agent");
	assert.ok(again.summary.includes("Scale 1.6×1×1.6 kept: drawn at the recipe times it."), again.summary);
	const edited = f.run("object.sculpt", { id: "cube", edits: [{ set: "top", color: "#112233" }], inMetres: true }, "agent");
	assert.ok(edited.summary.includes("Scale 1.6×1×1.6 kept: drawn at the recipe times it."), edited.summary);
	assert.equal(row(f).scaleX, 1.6, "edits carry no recipe to read in metres: the scale stays, and the summary says it");
	const stood = f.run("object.sculpt", { id: "cube", edits: [{ set: "top", position: [0, 0.9, 0] }], stand: true }, "agent");
	assert.ok(stood.summary.includes("Stand: parts moved down 0.4 m."), stood.summary);
	assert.ok(Math.abs(lowest(f)) < 1e-9);
	const metres = f.run("object.sculpt", { id: "cube", recipe: table(0), inMetres: true }, "agent");
	assert.ok(metres.summary.includes("Scale 1.6×1×1.6 set to 1: the recipe is in metres."), metres.summary);
	const one = f.run("object.sculpt", { id: "cube", recipe: table(0), inMetres: true }, "agent");
	assert.doesNotMatch(one.summary, /Scale/, "at scale 1 the recipe is in metres already: nothing to say");
	f.dispose();
	// a move the recipe's limits refuse: said, and the recipe stays as sent
	const g = objectsFixture([]);
	const far = g.run("object.sculpt", { name: "far", recipe: { version: 1, parts: [box("a", [1, 1, 1], [0, 239.9, 0]), box("b", [1, 1, 1], [0, -239.9, 0])] }, stand: true }, "agent");
	assert.match(far.summary, /Stand not done: parts\[a\]\.position\[1\]: must be within ±240 m/);
	assert.equal(sculptBounds(g.objects.read().find(o => o.id === far.affectedIds[0]).recipe).min[1], -240.4);
	g.dispose();
	console.log("PASS a kept scale is said on a re-sculpt and on edits; stand works on edits; a stand that cannot be done is said");
}

// parts taken in another form than sent are named; a part with no one meaning is left out as before
{
	const f = objectsFixture([]);
	const lathe = (id, profile, y = 0.4) => ({ id, shape: "lathe", size: [0.5, 0.8, 0.5], position: [0, y, 0], profile });
	const two = f.run("object.sculpt", { name: "vase", recipe: { version: 1, parts: [lathe("v", [[0.4, 0], [1, 1]])] } }, "agent");
	assert.deepEqual(two.warnings.map(w => [w.code, w.message]), [["PART_READ", "parts[v].profile: 2 points: a straight side, drawn with the halfway point [0.7, 0.5] added"]]);
	const id = two.affectedIds[0], recipe = () => f.objects.read().find(o => o.id === id).recipe;
	assert.deepEqual(recipe().parts[0].profile, [[0.4, 0], [0.7, 0.5], [1, 1]], "the stored profile is the one the warning names");
	const down = f.run("object.sculpt", { id, edits: [{ add: lathe("w", [[1, 1], [0.6, 0.5], [0.2, 0]], 1.2) }, { set: "v", color: "#aa3322" }] }, "agent");
	assert.deepEqual(down.warnings.map(w => [w.code, w.message]), [["PART_READ", "parts[w].profile: listed top to bottom: read bottom to top"]]);
	assert.deepEqual(recipe().parts.find(part => part.id === "w").profile, [[0.2, 0], [0.6, 0.5], [1, 1]]);
	const ring = f.run("object.sculpt", { name: "ring", recipe: { version: 1, parts: [{ id: "t", shape: "torus", size: [1, 1, 1.2], position: [0, 0.6, 0] }, box("a", [1, 0.4, 1], [0, 0.2, 0])] } }, "agent");
	assert.deepEqual(ring.warnings.map(w => w.code), ["PART_REFUSED"]);
	assert.match(ring.warnings[0].message, /torus's tube \(size\[2\]\) must be thinner than its outer diameter/);
	assert.deepEqual(f.objects.read().find(o => o.id === ring.affectedIds[0]).recipe.parts.map(part => part.id), ["a"]);
	f.dispose();
	console.log("PASS a 2-point and a top-to-bottom lathe profile are taken and named (recipe and edit); a tube thicker than its ring is left out and named");
}
process.exit(0);
