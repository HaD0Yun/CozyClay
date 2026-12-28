import assert from "node:assert/strict";
import { createSceneObject, normalizeSceneObject } from "../src/scene-objects.js";
import { freshObjectId, madeFields, nameHolder } from "../src/object-made.js";

// A project created in Studio may have provenance but no active agent.
const old = createSceneObject("cube", []);
const made = { by: "agent", turn: 2, motion: "flight", prop: "kite", card: "day" };
const row = normalizeSceneObject({ ...old, name: "연 날리기", made, note: "  kept  " });
assert.deepEqual(row.made, made);
assert.equal(row.note, "kept");
assert.deepEqual(normalizeSceneObject(JSON.parse(JSON.stringify(row))), row);
assert.deepEqual(madeFields(old), {});
assert.deepEqual(madeFields({ made: { turn: -1, by: 3, extra: "ignored" }, note: "  " }), {});
assert.equal(madeFields({ note: "A".repeat(130) }).note.length, 120);
assert.equal(nameHolder([row], row.name.normalize("NFD")), row);
assert.equal(nameHolder([row], "연_날리기"), row);
assert.equal(nameHolder([row], row.name, row.id), null);
assert.equal(freshObjectId("cube", [{ id: "cube" }, { id: "cube-2" }]), "cube-3");
assert.equal(freshObjectId("cube", [{ id: "three-id:cube" }]), "cube-2", "an added cube does not answer to the module's own cozyId");
console.log("PASS object metadata, names and identifiers survive legacy imports");
