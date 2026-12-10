#!/usr/bin/env node
// A made card (src/made-card-file.js): the `made-` id over the records in the root's frame, so the same object saved
// from another place or turn keeps one id; the `.cozymade.json` round trip and its refusals; the collector's rule for
// what a closed turn leaves (src/made-card-collect.js); and the placer (src/made-card-place.js): fresh ids and names,
// the root at the given place, every child's pose relative to the root kept, parent links to the copies.
import { webcrypto } from "node:crypto";
import { Euler, Quaternion } from "three";
import { createCutoutObject, createSceneObject, normalizeSceneObject } from "../src/kernel/doc-store.js";
import { isMadeAssetId, madeCardAssetIds, madeCardFileName, madeCardRecord, MADE_CARD_TYPE, parseMadeCard, readMadeCard, serializeMadeCard } from "../src/made-card-file.js";
import { collectMadeRoots, madeCardFromRoot } from "../src/made-card-collect.js";
import { placeMadeCard } from "../src/made-card-place.js";
import { isAssetId, normalizeAsset, unreachableAssetIds } from "../src/scene-assets.js";
import { assetKind } from "../src/asset-shelf.js";

let failures = 0;
function expect(name, condition, detail = "") {
	console.log(`${condition ? "PASS" : "FAIL"} ${name}${condition ? "" : ` — ${detail}`}`);
	if (!condition) failures += 1;
}
const subtle = webcrypto.subtle;
const near = (a, b, eps = 1e-6) => Math.abs(a - b) <= eps;
const turnOf = deg => ((((deg + 180) % 360) + 360) % 360) - 180;
const IMG = `img-${"a".repeat(32)}`;
const agent = (row, turn, extra = {}) => normalizeSceneObject({ ...row, ...extra, made: { by: "agent", turn } });
const DEG = Math.PI / 180;
// a record's orientation as the renderer builds it (props.jsx: XYZ Euler degrees)
const orientation = r => new Quaternion().setFromEuler(new Euler((r.rotX ?? 0) * DEG, (r.rot ?? 0) * DEG, (r.rotZ ?? 0) * DEG, "XYZ"));
const yaw = deg => new Quaternion().setFromEuler(new Euler(0, deg * DEG, 0, "XYZ"));
// true when `after` is `before` turned by `deg` about the vertical (the same orientation, either quaternion sign)
const turnedBy = (before, after, deg) => Math.abs(yaw(deg).multiply(orientation(before)).dot(orientation(after))) > 1 - 1e-9;

// A lamp: an Empty root turned 90 degrees at (2, 0.5, -1), a cube base under it and a cutout shade under the base.
function lamp({ x = 2, z = -1, rot = 90, ids = ["lamp", "base", "shade"] } = {}) {
	const rad = (rot * Math.PI) / 180, at = (dx, dz) => ({ x: x + Math.cos(rad) * dx + Math.sin(rad) * dz, z: z - Math.sin(rad) * dx + Math.cos(rad) * dz });
	const root = agent({ ...createSceneObject("empty", []), id: ids[0], name: "Lamp", x, y: 0.5, z, rot, note: "a reading lamp" }, 2);
	const base = agent({ ...createSceneObject("cube", []), id: ids[1], name: "Lamp base", ...at(0.4, 0), y: 0.5, rot: rot + 30, parent: ids[0], scaleY: 0.2 }, 2);
	const shade = agent({ ...createCutoutObject({ assetId: IMG, aspect: 1 }, []), id: ids[2], name: "Lamp shade", ...at(0.4, 0.3), y: 1.4, rot: rot - 10, rotX: 12, parent: ids[1] }, 2);
	return [root, base, shade];
}

// 1. The card of a root: the root and everything under it, poses in the root's frame, ids as links only.
const scene = lamp();
const card = madeCardFromRoot(scene, "lamp", { sceneId: "scene-1", madeAt: 1000 });
expect("a card holds the root first and every record under it", card.records.map(r => r.name).join("|") === "Lamp|Lamp base|Lamp shade");
expect("ids become links inside the card, parents follow them", card.records.map(r => `${r.id}<${r.parent}`).join(" ") === "p1<null p2<p1 p3<p2");
expect("the root stands on x = z = 0 facing yaw 0, its height kept", card.records[0].x === 0 && card.records[0].z === 0 && card.records[0].rot === 0 && card.records[0].y === 0.5);
expect("a child keeps its offset and turn relative to the root", near(card.records[1].x, 0.4) && near(card.records[1].z, 0) && near(card.records[1].rot, 30), JSON.stringify(card.records[1]));
expect("a tilted child keeps its orientation relative to the root", turnedBy(scene[2], card.records[2], -90) && near(card.records[2].y, 1.4), JSON.stringify(card.records[2]));
expect("a plain yaw stays a plain yaw (no 180 flips)", card.records[1].rotX === 0 && card.records[1].rotZ === 0);
expect("who made a record is the card's from, not the record's", card.records.every(r => r.made === undefined) && card.from.sceneId === "scene-1" && card.from.objectId === "lamp");
expect("the root's name and note are the card's", card.name === "Lamp" && card.note === "a reading lamp" && card.madeAt === 1000);
expect("a card names the asset ids its records point at", JSON.stringify([...new Set(madeCardAssetIds(card))]) === JSON.stringify([IMG]));
expect("a root not in the scene has no card", madeCardFromRoot(scene, "nope", { sceneId: "s" }) === null);

// 2. The id: made-<32 hex> of the records, stable across place, turn, key order and scene.
const record = await madeCardRecord(card, subtle);
expect("a card id is made-<32 hex> and the store accepts it", /^made-[0-9a-f]{32}$/.test(record.id) && isMadeAssetId(record.id) && isAssetId(record.id));
// the lamp moved and turned as one piece (and its records given other ids) in another scene
const elsewhere = placeMadeCard(card, [], { position: { x: -7, z: 4, rot: -135 } }).records.map((r, i) => ({ ...r, made: { by: "agent", turn: 5 }, id: ["a", "b", "c"][i], parent: [null, "a", "b"][i] }));
const moved = madeCardFromRoot(elsewhere, "a", { sceneId: "scene-2", madeAt: 5 });
expect("the same object saved elsewhere, turned and with other ids keeps the id", (await madeCardRecord(moved, subtle)).id === record.id);
const shuffled = { ...card, records: card.records.map(r => Object.fromEntries(Object.entries(r).reverse())) };
expect("key order does not split one card in two", (await madeCardRecord(shuffled, subtle)).id === record.id);
const renamed = { ...card, records: card.records.map((r, i) => (i === 1 ? { ...r, color: "#ff0000" } : r)) };
expect("a changed record is another card", (await madeCardRecord(renamed, subtle)).id !== record.id);
for (const bad of ["made-", `made-${"a".repeat(31)}`, `sculpt-${"a".repeat(32)}`, null]) expect(`isMadeAssetId refuses ${bad}`, !isMadeAssetId(bad));

// 3. The file round trip, the store record, and Manage storage leaving the card alone.
const THUMB = "data:image/png;base64,iVBORw0KGgo=";
const text = serializeMadeCard({ ...card, thumb: THUMB });
const parsed = parseMadeCard(text);
expect("serialize -> parse returns the same card", parsed.ok && JSON.stringify(parsed.card) === JSON.stringify({ name: "Lamp", note: "a reading lamp", records: card.records, thumb: THUMB, from: card.from, madeAt: 1000 }), parsed.error);
expect("the stored bytes are the file and read back as the card", readMadeCard(record)?.records.length === 3 && JSON.parse(new TextDecoder().decode(record.bytes)).format === "cozymade");
expect("normalizeAsset keeps a card record", normalizeAsset(record)?.type === MADE_CARD_TYPE && normalizeAsset({ ...record, type: "image/png" }) === null);
expect("Manage storage never sweeps a card", JSON.stringify(unreachableAssetIds([record.id, IMG], [])) === JSON.stringify([IMG]));
expect("a thumbnail that is not an image data URL is dropped", parseMadeCard(serializeMadeCard({ ...card, thumb: "javascript:alert(1)" })).card.thumb === null);
expect("the export file name is safe", madeCardFileName("My Lamp / v2!") === "My-Lamp-v2.cozymade.json" && madeCardFileName("") === "made.cozymade.json");
expect("the storage manager calls a card made, not a picture", assetKind(record) === "made" && assetKind({ id: IMG, name: "x.png" }) === "image");

const base = JSON.parse(text);
const file = patch => JSON.stringify({ ...base, ...patch });
const refusals = {
	empty: "",
	"not JSON": "{oops",
	"wrong format": file({ format: "cozysculpt" }),
	"version 2": file({ version: 2 }),
	"no records": file({ records: [] }),
	"root with a parent": file({ records: [{ ...base.records[0], parent: "p9" }, ...base.records.slice(1)] }),
	"dangling parent": file({ records: [base.records[0], { ...base.records[1], parent: "p7" }] }),
	"repeated id": file({ records: [base.records[0], { ...base.records[1], id: "p1" }] }),
	"no renderer": file({ records: [{ ...base.records[0], renderer: "" }] }),
	"pose not a number": file({ records: [{ ...base.records[0], x: "far" }] }),
	"rides a character": file({ records: [{ ...base.records[0], attach: { characterId: "c", bone: "hand_r" } }] }),
	"a from without its object": file({ from: { sceneId: "scene-1" } }),
	"too large": file({ pad: "x".repeat(5 * 1024 * 1024) }),
};
for (const [label, input] of Object.entries(refusals)) {
	const result = parseMadeCard(input);
	expect(`refused: ${label}`, result.ok === false && typeof result.error === "string" && result.error.length > 5, JSON.stringify(result).slice(0, 120));
}
const noOrigin = parseMadeCard(file({ from: null }));
expect("a card with no from reads, and is written without one", noOrigin.ok && noOrigin.card.from === null && !("from" in JSON.parse(serializeMadeCard(noOrigin.card)))
	&& (await madeCardRecord(noOrigin.card, subtle)).id === record.id, JSON.stringify(noOrigin).slice(0, 120));
let threw = false;
try { serializeMadeCard({ ...card, records: [] }); } catch { threw = true; }
expect("serialize throws on a refused card", threw);

// 4. The collector: roots an agent turn left, not the stand-ins, hidden, riding or other turns' roots.
const user = normalizeSceneObject({ ...createSceneObject("cube", []), id: "desk", name: "Desk", made: { by: "user" } });
const hat = agent({ ...createSceneObject("sphere", []), id: "hat", name: "Hat", parent: "desk" }, 2);
const old = agent({ ...createSceneObject("cone", []), id: "old", name: "Old" }, 1);
const standIn = normalizeSceneObject({ ...createSceneObject("cube", []), id: "bench", name: "bench", made: { by: "agent", turn: 2, motion: "run-1", prop: "bench" } });
const hidden = agent({ ...createSceneObject("cube", []), id: "ghost", name: "Ghost", hidden: true }, 2);
const rider = agent({ ...createSceneObject("cube", []), id: "cup", name: "Cup", attach: { characterId: "hero", bone: "chest" } }, 2);
const objects = [...scene, user, hat, old, standIn, hidden, rider];
const roots = collectMadeRoots(objects, 2);
expect("a turn's roots: what it made, and an older root it hung something under", JSON.stringify(roots) === JSON.stringify(["lamp", "desk"]), JSON.stringify(roots));
expect("another turn's objects are that turn's", JSON.stringify(collectMadeRoots(objects, 1)) === JSON.stringify(["old"]));
expect("a turn that made nothing, or no turn, leaves nothing", collectMadeRoots(objects, 3).length === 0 && collectMadeRoots(objects, null).length === 0 && collectMadeRoots(null, 2).length === 0);
expect("what the user made is never the agent's", collectMadeRoots(objects, 2, "user").length === 0);
const withStandInChild = [...scene, normalizeSceneObject({ ...standIn, parent: "lamp" })];
expect("a stand-in under a root is left out of its card", madeCardFromRoot(withStandInChild, "lamp", { sceneId: "s" }).records.length === 3);
expect("a removed record (a cancelled turn's) has nothing to save", collectMadeRoots(objects.filter(r => !r.made?.turn || r.made.turn !== 2), 2).length === 0);
// a copy of a card placed in the turn is on the shelf already; what the turn makes new under it saves that root
const copy = [normalizeSceneObject({ ...createSceneObject("empty", []), id: "copy", name: "Lamp 2", made: { by: "agent", turn: 2, card: `made-${"c".repeat(32)}` } }),
	normalizeSceneObject({ ...createSceneObject("cube", []), id: "copy-base", name: "Lamp base 2", parent: "copy", made: { by: "agent", turn: 2, card: `made-${"c".repeat(32)}` } })];
expect("a placed copy of a card keeps the card it came from on its record", copy.every(r => r.made.card === `made-${"c".repeat(32)}`));
expect("a placed copy of a card is not saved again", collectMadeRoots(copy, 2).length === 0);
const knob = agent({ ...createSceneObject("sphere", []), id: "knob", name: "Knob", parent: "copy-base" }, 2);
expect("something made new under a copy saves that root", JSON.stringify(collectMadeRoots([...copy, knob], 2)) === JSON.stringify(["copy"])
	&& madeCardFromRoot([...copy, knob], "copy", { sceneId: "s" }).records.every(r => r.made === undefined));
// what hangs under a left-out record is in no card, so it gives the root above no reason to be saved
const ridden = [user, normalizeSceneObject({ ...standIn, parent: "desk" }), agent({ ...createSceneObject("sphere", []), id: "bolt", name: "Bolt", parent: "bench" }, 2)];
expect("something made under a stand-in does not save the root above it", collectMadeRoots(ridden, 2).length === 0);

// 5. The placer: fresh ids and names against the scene, the root where asked, relative poses and links kept.
const placed = placeMadeCard(card, scene, { position: { x: 5, z: 3, rot: -40 } });
expect("placing answers records and the root id", Array.isArray(placed.records) && placed.records.length === 3 && placed.rootId === placed.records[0].id, placed.error);
const ids = new Set(scene.map(r => r.id)), names = new Set(scene.map(r => r.name));
expect("ids are fresh against the scene", placed.records.every(r => !ids.has(r.id)) && new Set(placed.records.map(r => r.id)).size === 3, placed.records.map(r => r.id).join(","));
expect("names are fresh against the scene", placed.records.every(r => !names.has(r.name)) && placed.records[0].name === "Lamp 2", placed.records.map(r => r.name).join(","));
expect("parent links point at the copies", placed.records[0].parent === null && placed.records[1].parent === placed.records[0].id && placed.records[2].parent === placed.records[1].id);
const [root, cube, shade] = placed.records;
expect("the root stands where asked, at the card's height", root.x === 5 && root.z === 3 && near(turnOf(root.rot), -40) && root.y === 0.5);
const dist = (a, b) => Math.hypot(a.x - b.x, a.y - b.y, a.z - b.z);
expect("children keep their distance to the root", near(dist(root, cube), dist(scene[0], scene[1])) && near(dist(root, shade), dist(scene[0], scene[2])));
expect("children keep their orientation relative to the root", near(turnOf(cube.rot - root.rot), 30) && turnedBy(scene[2], shade, -130), `${cube.rot} ${shade.rot} ${root.rot}`);
const back = placeMadeCard(card, [], { position: { x: 2, z: -1, rot: 90 } }).records;
expect("placed where it was saved, every record is back on its own pose", back.every((r, i) => near(r.x, scene[i].x) && near(r.y, scene[i].y) && near(r.z, scene[i].z) && turnedBy(scene[i], r, 0)));
expect("a cutout copy keeps its picture", shade.assetId === IMG);
expect("a given height lifts the whole group", (() => { const up = placeMadeCard(card, [], { position: { x: 0, y: 2, z: 0 } }); return up.records[0].y === 2 && near(up.records[2].y, 2.9); })());
expect("a name renames the root", placeMadeCard(card, [], { name: "Desk lamp" }).records[0].name === "Desk lamp");
const twice = placeMadeCard(card, [...scene, ...placed.records]);
expect("a second copy takes the next free ids and names", twice.records.every(r => !placed.records.some(p => p.id === r.id || p.name === r.name)));
expect("a card with no records is refused", typeof placeMadeCard({ records: [] }, []).error === "string" && typeof placeMadeCard(null, []).error === "string");
expect("a record this build cannot hold refuses the whole card", typeof placeMadeCard({ records: [{ ...card.records[0], renderer: "warp-drive" }] }, []).error === "string");
expect("a place where a record would be pulled back inside the scene's limits refuses the whole card", typeof placeMadeCard(card, [], { position: { x: 1e7, z: 0 } }).error === "string");
expect("placing never changes the card", JSON.stringify(card.records[0]) === JSON.stringify(madeCardFromRoot(scene, "lamp", { sceneId: "scene-1", madeAt: 1000 }).records[0]));

if (failures) {
	console.log(`\nverify-made-card: ${failures} failing`);
	process.exit(1);
}
console.log("\nverify-made-card: all green");
