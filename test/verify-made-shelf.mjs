#!/usr/bin/env node
// The made shelf (src/made-shelf.js) over the real scene-assets put/get/list/delete and an in-memory IndexedDB seam:
// put, the newest-first list, a later save of the same scene object replacing its card, delete, export text and
// import; the asset ids a kept card points at never offered as unused by Manage storage (nothing at all before the
// shelf is read); and the auto save (src/made-autosave.js) through the real bus: a finished agent turn's objects
// become cards, a cancelled turn's do not, a user's objects never do.
import { webcrypto } from "node:crypto";
import { createCutoutObject, createSceneObject, normalizeSceneObject } from "../src/kernel/doc-store.js";
import { unreachableAssetIds } from "../src/scene-assets.js";
import { madeCardFromRoot } from "../src/made-card-collect.js";
import { deleteMadeCard, exportMadeCard, importMadeCardFiles, madeShelfCards, putMadeCard, refreshMadeShelf, subscribeMadeShelf } from "../src/made-shelf.js";
import { saveMadeTurn, startMadeAutosave } from "../src/made-autosave.js";
import { turnClosed } from "../src/object-made.js";
import { objectsFixture } from "./bus/objects-fixture.mjs";

let failures = 0;
function expect(name, condition, detail = "") {
	console.log(`${condition ? "PASS" : "FAIL"} ${name}${condition ? "" : ` — ${detail}`}`);
	if (!condition) failures += 1;
}
const subtle = webcrypto.subtle;
const THUMB = "data:image/png;base64,iVBORw0KGgo=";
const IMG = `img-${"a".repeat(32)}`, ORPHAN = `img-${"e".repeat(32)}`;
const until = async (test, ms = 3000) => { for (const end = Date.now() + ms; Date.now() < end; await new Promise(r => setTimeout(r, 20))) if (test()) return true; return test(); };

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
const agent = (row, extra = {}) => normalizeSceneObject({ ...row, ...extra, made: { by: "agent", turn: 1 } });
const shadeScene = [agent({ ...createSceneObject("empty", []), id: "lamp", name: "Lamp" }), agent({ ...createCutoutObject({ assetId: IMG }, []), id: "shade", name: "Shade", parent: "lamp", y: 1 })];
let heard = 0;
const unsubscribe = subscribeMadeShelf(() => { heard += 1; });
const lampId = await putMadeCard({ ...madeCardFromRoot(shadeScene, "lamp", { sceneId: "s1", madeAt: 10 }), thumb: THUMB }, { openDb, subtle });
expect("a put card is listed with its thumbnail and from", madeShelfCards().length === 1 && madeShelfCards()[0].id === lampId && madeShelfCards()[0].thumb === THUMB && madeShelfCards()[0].from.objectId === "lamp");
expect("a kept card holds the pictures its records point at", JSON.stringify(unreachableAssetIds([IMG, ORPHAN, lampId], [])) === JSON.stringify([ORPHAN]));
const boxScene = [agent({ ...createSceneObject("cube", []), id: "box", name: "Box" })];
const boxId = await putMadeCard(madeCardFromRoot(boxScene, "box", { sceneId: "s1", madeAt: 20 }), { openDb, subtle });
expect("cards list newest first", madeShelfCards().map(c => c.name).join(",") === "Box,Lamp");
const biggerLamp = shadeScene.map(r => (r.id === "shade" ? { ...r, scaleX: 2 } : r));
const lamp2Id = await putMadeCard(madeCardFromRoot(biggerLamp, "lamp", { sceneId: "s1", madeAt: 30 }), { openDb, subtle });
expect("a later save of the same scene object replaces its card", lamp2Id !== lampId && madeShelfCards().length === 2 && !rows.has(lampId) && rows.has(lamp2Id));
await putMadeCard(madeCardFromRoot(biggerLamp, "lamp", { sceneId: "s2", madeAt: 40 }), { openDb, subtle });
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
const lamp3Id = await putMadeCard(madeCardFromRoot(widerLamp, "lamp", { sceneId: "s2", madeAt: 45 }), { openDb, subtle });
await importMadeCardFiles([{ name: "lamp.cozymade.json", text: async () => lampText }], { openDb });
expect("an imported card replaces no card and has no origin", rows.has(lamp3Id) && rows.has(lamp2Id) && madeShelfCards().find(c => c.id === lamp2Id)?.from === null, JSON.stringify(madeShelfCards().map(c => [c.id, c.from])));
// An object id can come back on another object after a reload: a save of an object made just now deletes no card.
const otherLamp = scale => [agent({ ...createSceneObject("sphere", []), id: "lamp", name: "Globe lamp", scaleY: scale })];
const globeId = await putMadeCard(madeCardFromRoot(otherLamp(1), "lamp", { sceneId: "s2", madeAt: 46 }), { openDb, subtle, fresh: true });
expect("a save of an object made just now deletes no card: the one that names its id stays, without its origin",
	rows.has(lamp3Id) && madeShelfCards().find(c => c.id === lamp3Id)?.from === null && madeShelfCards().find(c => c.id === globeId)?.from?.objectId === "lamp", JSON.stringify(madeShelfCards().map(c => [c.id, c.from])));
const globe2Id = await putMadeCard(madeCardFromRoot(otherLamp(2), "lamp", { sceneId: "s2", madeAt: 47 }), { openDb, subtle });
expect("a later save of that object replaces its own card only", globe2Id !== globeId && !rows.has(globeId) && rows.has(globe2Id) && rows.has(lamp3Id) && rows.has(lamp2Id));
for (const id of [lamp2Id, lamp3Id, globe2Id]) await deleteMadeCard(id, { openDb });
expect("once no card points at a picture it can be swept again", unreachableAssetIds([IMG], []).includes(IMG));
expect("the shelf heard every change", heard >= 7, String(heard));
unsubscribe();
expect("no IndexedDB reads as an empty shelf", (await refreshMadeShelf({ openDb: async () => { throw new Error("no IndexedDB"); } })).length === 0);
await refreshMadeShelf({ openDb });

// 3. saveMadeTurn: what a turn made, with the thumbnail the renderer answers; a failed render leaves no picture.
const before = madeShelfCards().length;
const turnSaved = await saveMadeTurn({ sceneId: "s1", objects: [...shadeScene, normalizeSceneObject({ ...createSceneObject("cone", []), id: "mine", made: { by: "user" } })], turn: 1 }, { openDb, subtle, renderThumb: async () => { throw new Error("no WebGL"); }, now: () => 50 });
expect("a turn's roots are saved, the user's are not", turnSaved.length === 1 && madeShelfCards().length === before + 1 && madeShelfCards()[0].thumb === null && madeShelfCards()[0].madeAt === 50);

// 4. The auto save through the real bus: finish saves, cancel saves nothing.
const listeners = new Set();
const target = { addEventListener: (type, fn) => listeners.add(fn), removeEventListener: (type, fn) => listeners.delete(fn) };
const f = objectsFixture([]);
f.ports.emitCommandEvent = detail => { if (detail?.type === "agent.turn.closed") turnClosed(detail.turnId); for (const fn of listeners) fn({ detail }); };
const stop = startMadeAutosave({ read: () => ({ sceneId: "scene-bus", objects: f.objects.read() }), target, defer: work => work(), openDb, subtle, renderThumb: async () => THUMB });
const turn = () => { const turnId = crypto.randomUUID(); const run = (id, args) => f.run(id, args, "agent", { turnId }); run("agent.turn.begin", { turnId }); return { run, turnId }; };
const fromBus = () => (madeShelfCards() ?? []).filter(c => c.from?.sceneId === "scene-bus");
const one = turn();
const cube = one.run("object.add", { kind: "cube", note: "a crate" }).affectedIds?.[0];
one.run("agent.turn.finish", { turnId: one.turnId });
expect("a finished agent turn's object becomes a card", await until(() => fromBus().length === 1) && fromBus()[0].from.objectId === cube && fromBus()[0].note === "a crate" && fromBus()[0].thumb === THUMB, JSON.stringify(fromBus()));
const two = turn();
const sphere = two.run("object.add", { kind: "sphere" }).affectedIds?.[0];
two.run("agent.turn.cancel", { turnId: two.turnId });
await new Promise(r => setTimeout(r, 200));
expect("a cancelled turn puts its object back and leaves no card", Boolean(sphere) && !f.objects.read().some(r => r.id === sphere) && fromBus().length === 1);
f.run("object.add", { kind: "cone" });
const three = turn();
three.run("agent.turn.finish", { turnId: three.turnId });
await new Promise(r => setTimeout(r, 200));
expect("a turn that made nothing, and the user's own object, leave no card", fromBus().length === 1);
// A copy of a card the agent places is on the shelf already; something made new under the copy saves that root.
const crateId = fromBus()[0].id, four = turn();
const copyRoot = four.run("object.add", { kind: crateId, placement: { x: 2, z: 1 } }).affectedIds?.[0];
four.run("agent.turn.finish", { turnId: four.turnId });
await new Promise(r => setTimeout(r, 200));
expect("a card's copy placed by the agent remembers its card and is not saved again", Boolean(copyRoot) && f.objects.read().find(r => r.id === copyRoot)?.made?.card === crateId
	&& fromBus().length === 1 && fromBus()[0].from.objectId === cube, JSON.stringify([copyRoot, f.objects.read().find(r => r.id === copyRoot)?.made, fromBus().map(c => c.from)]));
const five = turn();
five.run("object.add", { kind: "sphere", parent: copyRoot });
five.run("agent.turn.finish", { turnId: five.turnId });
expect("something made new under the copy saves that root as a card of its own", await until(() => fromBus().length === 2)
	&& fromBus().some(c => c.from.objectId === copyRoot && c.records.length === 2) && fromBus().some(c => c.id === crateId), JSON.stringify(fromBus().map(c => [c.from, c.records.length])));
stop();
expect("stop removes the listener", listeners.size === 0);
f.dispose();

if (failures) {
	console.log(`\nverify-made-shelf: ${failures} failing`);
	process.exit(1);
}
console.log("\nverify-made-shelf: all green");
process.exit(0);
