#!/usr/bin/env node
// What a model reads of a box person in a box project (receipts' boxFacts, entity rows) comes from the kernel probe
// (src/kernel/kernel-probe.js). On every fixture and on each fixture's people moved by rule (N spots each), every fact
// is checked against itself: the number in its text is its field (support "at y", inside "up to ... m", travel
// "moves ... m", facing "... deg"), its frames are written as its frames, it is in the receipt schema's shape.
import assert from "node:assert/strict";
import { readFileSync, readdirSync } from "node:fs";
import { loadKernelWasm } from "../../src/kernel/kernel-wasm.js";
import { installKernelProbe } from "../../src/kernel/kernel-probe.js";
import { activeScene } from "../../src/kernel/kernel-doc.js";
import { validateReceipt } from "../../src/studio-agent-protocol.js";

const N = Number(process.argv[2] ?? 40);
const root = new URL("../../native/kernel/fixtures/", import.meta.url);
const kernel = await loadKernelWasm();
let current = null;
const probe = installKernelProbe(kernel, () => current);
let seed = 7, facts = 0, checked = 0;
const random = () => { seed = (seed * 1103515245 + 12345) % 2147483648; return seed / 2147483648; };
const number = (text, pattern) => { const m = text.match(pattern); return m ? Number(m[1]) : undefined; };
for (const file of readdirSync(root).filter(f => f.endsWith(".cclayproject"))) {
	const scene = activeScene(JSON.parse(readFileSync(new URL(file, root), "utf8")));
	for (let run = 0; run <= N; run++) {
		const characters = scene.stage.characters.map(c => run === 0 ? c : { ...c, x: Math.round((c.x + random() * 2 - 1) * 100) / 100, z: Math.round((c.z + random() * 2 - 1) * 100) / 100, posture: ["stand", "sit", "lie"][Math.floor(random() * 3)] });
		current = { objects: scene.objects, characters, frameCount: scene.shotDocument?.frameCount ?? 360 };
		for (const [id, list] of probe.boxPersonFacts(current)) for (const fact of list) {
			facts++;
			assert.equal(fact.characterId, id);
			const [first, last] = fact.frames;
			assert.ok(fact.text.startsWith(first === last ? `frame ${first}` : `frames ${first}-${last}`), fact.text);
			if (fact.kind === "support") { assert.equal(number(fact.text, /at y (-?[\d.]+)/), fact.y, fact.text); checked++; }
			if (fact.kind === "inside") { assert.equal(number(fact.text, /up to ([\d.]+) m/), fact.depthM, fact.text); checked++; }
			if (fact.kind === "travel") { assert.equal(number(fact.text, /moves ([\d.]+) m/), fact.distanceM, fact.text); checked++; }
			if (fact.kind === "facing" && fact.angleDeg !== null) { assert.equal(number(fact.text, /is (-?\d+) deg/), fact.angleDeg, fact.text); checked++; }
		}
		// the shape the receipts carry: a receipt with these facts validates
		const all = [...probe.boxPersonFacts(current).values()].flat().slice(0, 24);
		validateReceipt({ ok: true, commandId: "c", receiptId: "r", host: { workspaceId: "w", documentEpoch: "d", sceneId: "s", sceneEpoch: "e" }, action: "character.move", status: "noop", authored: false, mutated: false, revision: { before: 1, after: 1 }, affectedIds: [], delta: [], checks: { coverage: "studio-action:character.move" }, warnings: [], undo: null, boxFacts: all });
	}
}
console.log(`PASS ${facts} facts from the kernel probe: frames written as the frames, ${checked} numbers in their texts equal to their fields, every set valid in a receipt`);
