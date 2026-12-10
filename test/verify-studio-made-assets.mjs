#!/usr/bin/env node
// The made cards for the Studio agent (src/studio-made-assets.js): their rows in the turn context's asset list
// after the catalogue and the imported assets, newest first; the 48-row cap and the 64 KiB trim cut them before any
// other asset row and the context counts the cut ones (madeOmitted); the catalogue word search over name and note,
// bounded, with the count left out; object.add { kind: <card id> } placing a copy as one write, stamped as the
// caller's, answering root, part count and size, and refusing an unknown card by its id.
import { webcrypto } from "node:crypto";
import { createSceneObject, normalizeSceneObject } from "../src/kernel/doc-store.js";
import { madeCardFromRoot } from "../src/made-card-collect.js";
import { madeShelfCards, putMadeCard, refreshMadeShelf } from "../src/made-shelf.js";
import { madeAssetRows, searchMadeCards } from "../src/studio-made-assets.js";
import { studioAssetList } from "../src/studio-asset-list.js";
import { buildStudioContext } from "../src/studio-agent-context.js";
import { STUDIO_CONTEXT_LIMITS, STUDIO_TOOL_FAMILIES } from "../src/studio-agent-protocol.js";
import { createStudioAppActions } from "../src/commands/index.js";
import { stampWrite } from "../src/object-made.js";

let failures = 0;
function expect(name, condition, detail = "") {
	console.log(`${condition ? "PASS" : "FAIL"} ${name}${condition ? "" : ` — ${detail}`}`);
	if (!condition) failures += 1;
}
const hex = n => n.toString(16).padStart(32, "0");
const card = (n, name, note = "") => ({ id: `made-${hex(n)}`, name, note, records: [{ id: "p1" }], from: { sceneId: "s", objectId: `o${n}` }, madeAt: n });

// 1. The asset list: catalogue kinds, imported assets, then made rows newest first (the shelf's order).
const cards = [card(3, "Red chair", "a wooden chair for the kitchen"), card(2, "Lamp"), card(1, "Old crate", "storage")];
const list = studioAssetList([{ id: "pic", renderer: "cutout", assetId: `img-${hex(9)}`, name: "Poster" }], madeAssetRows(cards));
const catalogueCount = list.filter(row => row.kind).length, madeRows = list.filter(row => row.type === "made");
expect("made rows come after the catalogue kinds and the imported assets, newest first", catalogueCount > 0 && list.findIndex(row => row.type === "made") === catalogueCount + 1
	&& madeRows.map(row => row.name).join(",") === "Red chair,Lamp,Old crate", JSON.stringify(list.slice(catalogueCount)));
expect("a made row is { id, name, type: made, note? }", JSON.stringify(madeRows[0]) === JSON.stringify({ id: cards[0].id, name: "Red chair", type: "made", note: "a wooden chair for the kitchen" })
	&& !("note" in madeRows[1]), JSON.stringify(madeRows));
expect("before the shelf is read there are no made rows", madeAssetRows(null).length === 0);

// 2. The context: the cap keeps the catalogue and the newest cards and counts the rest; the byte trim does the same.
const contextInput = assets => ({ schema: "studio-context-v1", host: { surface: "studio", workspaceId: "tab-7", workspaceHandle: null, documentEpoch: "doc-3", sceneId: "scene-main", sceneEpoch: "open-4" },
	revision: { scene: 1, physics: 1, view: 1 }, units: { distance: "m", angle: "deg", up: "+Y", yawZero: "+Z", yawPositiveToward: "+X", pivot: "base", fps: 24, rangeEnd: "exclusive" },
	scene: { name: "Workshop", aspect: "16:9", floorY: 0, frameCount: 48, objectCount: 0, characterCount: 0 }, selection: null, activeCharacterId: null,
	view: { mode: "scene", frame: 0, playing: false, lookThrough: false, grid: false, autoColor: false }, shot: null, camera: null,
	entities: [], entityPage: { returned: 0, total: 0, truncated: false, nextCursor: null }, shots: [], shotsTruncated: false, assets, recentReceipts: [], jobs: [],
	capabilities: { profile: "studio-slice-1", tools: [...STUDIO_TOOL_FAMILIES] } });
const many = Array.from({ length: 60 }, (_, i) => card(100 - i, `Card ${i}`, `note ${i} ${"x".repeat(100)}`));
const capped = buildStudioContext(contextInput(studioAssetList([], madeAssetRows(many))));
const keptMade = capped.assets.filter(row => row.type === "made");
expect("the 48-row cap keeps every catalogue kind and the newest cards, and counts the cut ones", capped.assets.length === STUDIO_CONTEXT_LIMITS.assets
	&& capped.assets.filter(row => row.kind).length === catalogueCount && keptMade[0].name === "Card 0" && capped.madeOmitted === 60 - keptMade.length, JSON.stringify({ n: capped.assets.length, omitted: capped.madeOmitted }));
const few = buildStudioContext(contextInput(studioAssetList([], madeAssetRows(cards))));
expect("nothing cut: no madeOmitted", few.assets.filter(row => row.type === "made").length === 3 && !("madeOmitted" in few));
const actions = Array.from({ length: 385 }, (_, i) => ({ id: `pad.action${i}`, label: `${"label ".repeat(19)}${i}`, kind: "transient" }));
const trimmed = buildStudioContext({ ...contextInput(studioAssetList([], madeAssetRows(many))), actions });
const trimmedMade = trimmed.assets.filter(row => row.type === "made").length;
expect("the 64 KiB trim cuts made rows before a catalogue kind, and counts them", trimmedMade < keptMade.length && trimmed.assets.filter(row => row.kind).length === catalogueCount
	&& trimmed.madeOmitted === 60 - trimmedMade, JSON.stringify({ made: trimmedMade, omitted: trimmed.madeOmitted }));

// 3. The catalogue search: every word, in the name or the note, any case; bounded, with what was left out.
expect("a word in the note finds its card", searchMadeCards({ query: "KITCHEN" }, cards).made.map(row => row.name).join() === "Red chair");
expect("every word must be there", searchMadeCards({ query: "chair storage" }, cards).made.length === 0 && searchMadeCards({ query: "wooden chair" }, cards).made.length === 1);
const bounded = searchMadeCards({ limit: 2 }, cards);
expect("no query lists the newest, at most limit, and counts the rest", bounded.made.map(row => row.name).join() === "Red chair,Lamp" && bounded.madeLeftOut === 1 && bounded.madeTotal === 3 && bounded.made[0].parts === 1, JSON.stringify(bounded));
expect("an unread shelf says so", searchMadeCards({}, null).madeShelfRead === false);

// 4. object.add { kind: <card id> }: a copy, one write, stamped as the caller's, answering what landed.
const rows = new Map();
const memoryDb = () => ({ close() {}, transaction() {
	const tx = { objectStore: () => ({
		put(value) { queueMicrotask(() => { rows.set(value.id, structuredClone(value)); tx.oncomplete(); }); },
		delete(id) { queueMicrotask(() => { rows.delete(id); tx.oncomplete(); }); },
		get(id) { const req = {}; queueMicrotask(() => { req.result = structuredClone(rows.get(id)); req.onsuccess(); }); return req; },
		getAllKeys() { const req = {}; queueMicrotask(() => { req.result = [...rows.keys()]; req.onsuccess(); }); return req; },
	}) };
	return tx;
} });
const openDb = async () => memoryDb();
await refreshMadeShelf({ openDb });
const agentRow = row => normalizeSceneObject({ ...row, made: { by: "agent", turn: 1 } });
const table = [agentRow({ ...createSceneObject("empty", []), id: "table", name: "Table", note: "a small side table" }),
	agentRow({ ...createSceneObject("cube", []), id: "top", name: "Top", parent: "table", y: 0.7, scaleX: 0.8, scaleY: 0.05, scaleZ: 0.5 }),
	agentRow({ ...createSceneObject("cylinder", []), id: "leg", name: "Leg", parent: "table", scaleX: 0.05, scaleY: 0.7, scaleZ: 0.05 })];
const tableId = await putMadeCard(madeCardFromRoot(table, "table", { sceneId: "s1", madeAt: 5 }), { openDb, subtle: webcrypto.subtle });
expect("the card is on the shelf", madeShelfCards().some(row => row.id === tableId));

let objects = [normalizeSceneObject({ ...createSceneObject("cube", []), id: "cube", name: "Table" })], writes = 0;
const store = { read: () => objects, write: next => { writes += 1; objects = stampWrite(objects, next); } };
const registry = createStudioAppActions({ state: () => ({ objects, characters: [], frameCount: 48 }), storeDomain: name => (name === "objects" ? store : null) });
const placed = registry.run("object.add", { kind: tableId, placement: { x: 2, z: -1, rot: 90 } }, { origin: "agent", turnId: null });
const added = objects.filter(row => placed.affectedIds.includes(row.id)), root = added.find(row => row.id === placed.output.rootId);
expect("object.add with a card id writes the whole card once", writes === 1 && added.length === 3 && objects.length === 4, JSON.stringify(placed));
expect("the copy has fresh ids and names, its parts hang off its root", root && root.id !== "table" && root.name === "Table 2" && added.filter(row => row.parent === root.id).length === 2, JSON.stringify(added.map(r => [r.id, r.name, r.parent])));
expect("the root stands at the placement", root && root.x === 2 && root.z === -1 && Math.abs((root.rot ?? 0) - 90) < 1e-6, JSON.stringify(root));
expect("the new records are stamped as the caller's and remember the card they are a copy of", added.every(row => row.made?.by === "agent" && row.made.card === tableId)
	&& added.every(row => normalizeSceneObject(row).made?.card === tableId), JSON.stringify(added.map(r => r.made)));
expect("the answer says root, parts and size", placed.output.rootId === root?.id && placed.output.parts === 3 && placed.output.size.height > 0.7 && placed.output.size.height < 0.8
	&& /as \S+: 3 parts, [\d.]+ x [\d.]+ x [\d.]+ m/.test(placed.summary), JSON.stringify(placed));
let refused = null;
try { registry.run("object.add", { kind: `made-${hex(7)}` }, { origin: "agent" }); } catch (error) { refused = error; }
expect("an unknown card id is refused naming the id", refused?.code === "INVALID_ARGUMENT" && refused.message.includes(`made-${hex(7)}`) && writes === 1, String(refused));
const plain = registry.run("object.add", { kind: "sphere" }, { origin: "agent" });
expect("a catalogue kind still adds one object", plain.affectedIds.length === 1 && objects.length === 5);

if (failures) {
	console.log(`\nverify-studio-made-assets: ${failures} failing`);
	process.exit(1);
}
console.log("\nverify-studio-made-assets: all green");
process.exit(0);
