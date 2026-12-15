#!/usr/bin/env node
// Imported .cozymade.json cards. Coordinates are relative to the root.
import { webcrypto } from "node:crypto";
import { Euler, Quaternion } from "three";
import { createCutoutObject, createSceneObject } from "../src/scene-objects.js";
import { isMadeAssetId, madeCardAssetIds, madeCardFileName, madeCardRecord, MADE_CARD_TYPE, parseMadeCard, readMadeCard, serializeMadeCard } from "../src/made-card-file.js";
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
const DEG = Math.PI / 180;
// a record's orientation as the renderer builds it (props.jsx: XYZ Euler degrees)
const orientation = r => new Quaternion().setFromEuler(new Euler((r.rotX ?? 0) * DEG, (r.rot ?? 0) * DEG, (r.rotZ ?? 0) * DEG, "XYZ"));
const yaw = deg => new Quaternion().setFromEuler(new Euler(0, deg * DEG, 0, "XYZ"));
// true when `after` is `before` turned by `deg` about the vertical (the same orientation, either quaternion sign)
const turnedBy = (before, after, deg) => Math.abs(yaw(deg).multiply(orientation(before)).dot(orientation(after))) > 1 - 1e-9;

const card = {
	name: "Lamp", note: "a reading lamp", from: { sceneId: "scene-1", objectId: "lamp" }, madeAt: 1000,
	records: [
		{ ...createSceneObject("empty", []), id: "p1", name: "Lamp", parent: null, x: 0, y: 0.5, z: 0, rot: 0 },
		{ ...createSceneObject("cube", []), id: "p2", name: "Lamp base", parent: "p1", x: 0.4, y: 0.5, z: 0, rot: 30, scaleY: 0.2 },
		{ ...createCutoutObject({ assetId: IMG, aspect: 1 }, []), id: "p3", name: "Lamp shade", parent: "p2", x: 0.4, y: 1.4, z: 0.3, rot: -10, rotX: 12 },
	],
};
const original = JSON.stringify(card);
const scene = card.records;
expect("a card names the asset ids its records point at", JSON.stringify([...new Set(madeCardAssetIds(card))]) === JSON.stringify([IMG]));
const record = await madeCardRecord(card, subtle);
expect("a card id is made-<32 hex> and the store accepts it", /^made-[0-9a-f]{32}$/.test(record.id) && isMadeAssetId(record.id) && isAssetId(record.id));
const shuffled = { ...card, records: card.records.map(r => Object.fromEntries(Object.entries(r).reverse())) };
expect("key order does not split one card in two", (await madeCardRecord(shuffled, subtle)).id === record.id);
const renamed = { ...card, records: card.records.map((r, i) => (i === 1 ? { ...r, color: "#ff0000" } : r)) };
expect("a changed record is another card", (await madeCardRecord(renamed, subtle)).id !== record.id);
for (const bad of ["made-", `made-${"a".repeat(31)}`, `sculpt-${"a".repeat(32)}`, null]) expect(`isMadeAssetId refuses ${bad}`, !isMadeAssetId(bad));

// The file round trip, the store record, and Manage storage leaving the card alone.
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

// The placer: fresh ids and names against the scene, the root where asked, relative poses and links kept.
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
expect("rotation keeps relative orientation", near(turnOf(cube.rot - root.rot), 30) && turnedBy(scene[2], shade, -40));
const back = placeMadeCard(card, [], { position: { x: 0, z: 0, rot: 0 } }).records;
expect("placed where it was saved, every record is back on its own pose", back.every((r, i) => near(r.x, scene[i].x) && near(r.y, scene[i].y) && near(r.z, scene[i].z) && turnedBy(scene[i], r, 0)));
expect("a cutout copy keeps its picture", shade.assetId === IMG);
expect("a given height lifts the whole group", (() => { const up = placeMadeCard(card, [], { position: { x: 0, y: 2, z: 0 } }); return up.records[0].y === 2 && near(up.records[2].y, 2.9); })());
expect("a name renames the root", placeMadeCard(card, [], { name: "Desk lamp" }).records[0].name === "Desk lamp");
const twice = placeMadeCard(card, [...scene, ...placed.records]);
expect("a second copy takes the next free ids and names", twice.records.every(r => !placed.records.some(p => p.id === r.id || p.name === r.name)));
expect("a card with no records is refused", typeof placeMadeCard({ records: [] }, []).error === "string" && typeof placeMadeCard(null, []).error === "string");
expect("a record this build cannot hold refuses the whole card", typeof placeMadeCard({ records: [{ ...card.records[0], renderer: "warp-drive" }] }, []).error === "string");
expect("a place where a record would be pulled back inside the scene's limits refuses the whole card", typeof placeMadeCard(card, [], { position: { x: 1e7, z: 0 } }).error === "string");
expect("placing never changes the card", JSON.stringify(card) === original);

if (failures) {
	console.log(`\nverify-made-card: ${failures} failing`);
	process.exit(1);
}
console.log("\nverify-made-card: all green");
