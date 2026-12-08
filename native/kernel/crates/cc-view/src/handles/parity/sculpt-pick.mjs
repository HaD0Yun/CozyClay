// The JS original of src/sculpt-pick.js (sculptPartTree, pickSculptPart, sculptPartMeshIds), run in Node: the tree of
// every recipe in a records file (one JSON record per line, `record.recipe`) and of seeded recipes (parents out of
// order, missing ids, cycles left out, op flags of every kind), and picks over seeded hit lists through a stand-in
// raycaster. Prints { cases }.
// Usage: node sculpt-pick.mjs <repo root> <records.jsonl> [limit] [seed]
import { pathToFileURL } from "node:url";
import { readFileSync } from "node:fs";
import path from "node:path";

const [root, records, limitArg, seedArg] = process.argv.slice(2);
const { pickSculptPart, sculptPartTree, sculptPartMeshIds } = await import(pathToFileURL(path.join(root, "src/sculpt-pick.js")).href);
const limit = Number(limitArg ?? 20000);
let s = Number(seedArg ?? 5) >>> 0;
const rand = () => ((s = (Math.imul(s, 1664525) + 1013904223) >>> 0) / 4294967296);
const pick = (list) => list[Math.floor(rand() * list.length)];

const cases = [];
const seen = new Set();
for (const line of readFileSync(records, "utf8").split("\n")) {
	if (!line || cases.length >= limit) continue;
	const recipe = JSON.parse(line).record?.recipe;
	if (!recipe) continue;
	const key = JSON.stringify(recipe.parts?.map((p) => [p.id, p.parent, p.mirror, p.op, p.shape]));
	if (seen.has(key)) continue;
	seen.add(key);
	cases.push({ kind: "tree", recipe: { parts: recipe.parts }, out: sculptPartTree(recipe) });
}
const ids = ["a", "b", "c", "d", "a.mirror", "", 3];
for (let i = 0; i < 2000; i++) {
	const n = Math.floor(rand() * 6);
	const parts = [];
	for (let k = 0; k < n; k++) {
		const part = {};
		if (rand() < 0.9) part.id = `p${k}`;
		if (rand() < 0.8) part.shape = pick(["box", "sphere", "cylinder", 2]);
		// parents name earlier or later parts, or none: never a cycle (the JS recurses without end on one)
		if (rand() < 0.6 && k > 0) part.parent = rand() < 0.8 ? `p${Math.floor(rand() * k)}` : pick([null, "zz", 0]);
		if (rand() < 0.4) part.mirror = pick([true, false, "yes", 1]);
		if (rand() < 0.4) part.op = pick(["subtract", "", 0, 1, null, false, true, {}]);
		parts.push(part);
	}
	// shuffle so a child may come before its parent in recipe order
	for (let k = parts.length - 1; k > 0; k--) { const j = Math.floor(rand() * (k + 1)); [parts[k], parts[j]] = [parts[j], parts[k]]; }
	const recipe = rand() < 0.05 ? pick([{}, { parts: null }, { parts: "x" }]) : { parts };
	cases.push({ kind: "tree", recipe, out: sculptPartTree(recipe) });

	const tags = Array.from({ length: Math.floor(rand() * 4) }, () => (rand() < 0.25 ? {} : { tag: pick([...ids, null, 0, false]) }));
	const raycaster = { intersectObjects: () => tags.map((t) => ({ object: { userData: "tag" in t ? { sculptPart: t.tag } : {} } })) };
	const out = pickSculptPart(raycaster, []);
	cases.push({ kind: "pick", tags, out, meshIds: sculptPartMeshIds(out) });
}
process.stdout.write(JSON.stringify({ cases }));
