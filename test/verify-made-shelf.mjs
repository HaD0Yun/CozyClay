#!/usr/bin/env node
import "./english.mjs";
// The made shelf (src/made-shelf.js) over the real scene-assets put/get/list/delete and an in-memory IndexedDB seam:
// put, the newest-first list, a later save of the same scene object replacing its card, delete, export text and
// import; the asset ids a kept card points at never offered as unused by Manage storage (nothing at all before the
// shelf is read).
import { webcrypto } from "node:crypto";
import { createCutoutObject, createSceneObject, normalizeSceneObject } from "../src/scene-objects.js";
import { unreachableAssetIds } from "../src/scene-assets.js";
import { deleteMadeCard, exportMadeCard, importMadeCardFiles, madeShelfCards, putMadeCard, refreshMadeShelf, subscribeMadeShelf } from "../src/made-shelf.js";

let failures = 0;
function expect(name, condition, detail = "") {
	console.log(`${condition ? "PASS" : "FAIL"} ${name}${condition ? "" : ` — ${detail}`}`);
	if (!condition) failures += 1;
}
const subtle = webcrypto.subtle;
const THUMB = "data:image/png;base64,iVBORw0KGgo=";
const IMG = `img-${"a".repeat(32)}`, ORPHAN = `img-${"e".repeat(32)}`;

const rows = new Map();
const memoryDb = () => ({
	close() {},
	transaction() {
		const tx = { objectStore: () => ({
			put(value) { queueMicrotask(() => { rows.set(value.id, structuredClone(value)); tx.oncomplete(); }); },
			delete(id) { queueMicrotask(() => { rows.delete(id); tx.oncomplete(); }); },
			get(id) { const req = {}; queueMicrotask(() => { req.result = structuredClone(rows.get(id)); req.onsuccess(); }); return req; },
			getAllKeys() { const req = {}; queueMicrotask(() => { req.result = [...rows.keys()]; req.onsuccess(); }); return req; },
		}) };
		return tx;
	},
});
const openDb = async () => memoryDb();
rows.set(IMG, { id: IMG, type: "image/png", width: 1, height: 1, bytes: new ArrayBuffer(4), name: "shade.png" });

// 1. Before the shelf is read nothing is offered as unused: any picture could be a card's.
expect("a process that never reads the shelf holds nothing", unreachableAssetIds([IMG, ORPHAN], []).length === 2);
{
	const reading = refreshMadeShelf({ openDb });
	expect("while the first read runs, Manage storage offers nothing", unreachableAssetIds([IMG, ORPHAN], []).length === 0);
	await reading;
}
expect("an empty store reads as an empty shelf", (await refreshMadeShelf({ openDb })).length === 0 && JSON.stringify(unreachableAssetIds([IMG, ORPHAN], [])) === JSON.stringify([IMG, ORPHAN]));

// 2. put, list, replace by from, delete.
const cardFor = (records, objectId, { sceneId, madeAt }) => ({
	name: records[0].name, records, from: { sceneId, objectId }, madeAt,
});
const shadeScene = [normalizeSceneObject({ ...createSceneObject("empty", []), id: "lamp", name: "Lamp" }), normalizeSceneObject({ ...createCutoutObject({ assetId: IMG }, []), id: "shade", name: "Shade", parent: "lamp", y: 1 })];
let heard = 0;
const unsubscribe = subscribeMadeShelf(() => { heard += 1; });
const lampId = await putMadeCard({ ...cardFor(shadeScene, "lamp", { sceneId: "s1", madeAt: 10 }), thumb: THUMB }, { openDb, subtle });
expect("a put card is listed with its thumbnail and from", madeShelfCards().length === 1 && madeShelfCards()[0].id === lampId && madeShelfCards()[0].thumb === THUMB && madeShelfCards()[0].from.objectId === "lamp");
expect("a kept card holds the pictures its records point at", JSON.stringify(unreachableAssetIds([IMG, ORPHAN, lampId], [])) === JSON.stringify([ORPHAN]));
const boxScene = [normalizeSceneObject({ ...createSceneObject("cube", []), id: "box", name: "Box" })];
const boxId = await putMadeCard(cardFor(boxScene, "box", { sceneId: "s1", madeAt: 20 }), { openDb, subtle });
expect("cards list newest first", madeShelfCards().map(c => c.name).join(",") === "Box,Lamp");
const biggerLamp = shadeScene.map(r => (r.id === "shade" ? { ...r, scaleX: 2 } : r));
const lamp2Id = await putMadeCard(cardFor(biggerLamp, "lamp", { sceneId: "s1", madeAt: 30 }), { openDb, subtle });
expect("a later save of the same scene object replaces its card", lamp2Id !== lampId && madeShelfCards().length === 2 && !rows.has(lampId) && rows.has(lamp2Id));
await putMadeCard(cardFor(biggerLamp, "lamp", { sceneId: "s2", madeAt: 40 }), { openDb, subtle });
expect("the same records from another scene's object are one card (its from is the later save's)", madeShelfCards().length === 2 && madeShelfCards().find(c => c.id === lamp2Id).from.sceneId === "s2");
let saved = null;
expect("export answers a line and saves the stored text", /Saved Box\.cozymade\.json/.test(await exportMadeCard({ id: boxId, name: "Box" }, { openDb, save: async (blob, name) => { saved = await blob.text(); return { name }; } })) && JSON.parse(saved).format === "cozymade");
expect("deleting a card says yes and the list drops it", await deleteMadeCard(boxId, { openDb }) && madeShelfCards().length === 1 && rows.has(IMG));
expect("the shelf deletes only cards", (await deleteMadeCard(IMG, { openDb })) === false && rows.has(IMG));
expect("import of the exported text restores the card", /Imported Box/.test(await importMadeCardFiles([{ name: "box.cozymade.json", text: async () => saved }], { openDb })) && madeShelfCards().some(c => c.id === boxId));
expect("import names a refused file", /scene\.json: the file is not a \.cozymade\.json/.test(await importMadeCardFiles([{ name: "scene.json", text: async () => "{\"format\":\"cozyscene\"}" }], { openDb })));
// An imported file is no save of a scene object: it replaces no card and comes in without an origin.
let lampText = null;
await exportMadeCard({ id: lamp2Id, name: "Lamp" }, { openDb, save: async (blob, name) => { lampText = await blob.text(); return { name }; } });
const widerLamp = shadeScene.map(r => (r.id === "shade" ? { ...r, scaleX: 3 } : r));
const lamp3Id = await putMadeCard(cardFor(widerLamp, "lamp", { sceneId: "s2", madeAt: 45 }), { openDb, subtle });
await importMadeCardFiles([{ name: "lamp.cozymade.json", text: async () => lampText }], { openDb });
expect("an imported card replaces no card and has no origin", rows.has(lamp3Id) && rows.has(lamp2Id) && madeShelfCards().find(c => c.id === lamp2Id)?.from === null, JSON.stringify(madeShelfCards().map(c => [c.id, c.from])));
// An object id can come back on another object after a reload: a save of an object made just now deletes no card.
const otherLamp = scale => [normalizeSceneObject({ ...createSceneObject("sphere", []), id: "lamp", name: "Globe lamp", scaleY: scale })];
const globeId = await putMadeCard(cardFor(otherLamp(1), "lamp", { sceneId: "s2", madeAt: 46 }), { openDb, subtle, fresh: true });
expect("a save of an object made just now deletes no card: the one that names its id stays, without its origin",
	rows.has(lamp3Id) && madeShelfCards().find(c => c.id === lamp3Id)?.from === null && madeShelfCards().find(c => c.id === globeId)?.from?.objectId === "lamp", JSON.stringify(madeShelfCards().map(c => [c.id, c.from])));
const globe2Id = await putMadeCard(cardFor(otherLamp(2), "lamp", { sceneId: "s2", madeAt: 47 }), { openDb, subtle });
expect("a later save of that object replaces its own card only", globe2Id !== globeId && !rows.has(globeId) && rows.has(globe2Id) && rows.has(lamp3Id) && rows.has(lamp2Id));
for (const id of [lamp2Id, lamp3Id, globe2Id]) await deleteMadeCard(id, { openDb });
expect("once no card points at a picture it can be swept again", unreachableAssetIds([IMG], []).includes(IMG));
expect("the shelf heard every change", heard >= 7, String(heard));
unsubscribe();
expect("no IndexedDB reads as an empty shelf", (await refreshMadeShelf({ openDb: async () => { throw new Error("no IndexedDB"); } })).length === 0);
await refreshMadeShelf({ openDb });
if (failures) {
	console.log(`\nverify-made-shelf: ${failures} failing`);
	process.exit(1);
}
console.log("\nverify-made-shelf: all green");
process.exit(0);
