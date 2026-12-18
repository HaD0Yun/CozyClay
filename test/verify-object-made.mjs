#!/usr/bin/env node
// What a scene object remembers about itself (src/object-made.js), through the real bus, objects domain and binding:
// an id names one object while the Studio runs (a removed id is never given to a new object, also after another scene
// was loaded in between; undo and redo give records back with their ids; a loaded scene keeps its ids), who made each
// object and in which agent turn, told in the rows and the document a caller reads except for what that caller made
// itself in the turn that still runs, the note its maker gave it, a motion's mark on its stand-ins, names that would
// make a handle ambiguous refused to a model with what holds them and never to the user, and a removed group's parts said.
import assert from "node:assert/strict";
import { objectsFixture } from "./bus/objects-fixture.mjs";
import { createSceneObject, normalizeSceneObject } from "../src/kernel/doc-store.js";
import { madeText, nameHolder, turnClosed } from "../src/object-made.js";

let failures = 0;
async function check(name, fn) {
	try { await fn(); console.log(`PASS ${name}`); } catch (error) { failures += 1; console.log(`FAIL ${name} - ${error.stack?.split("\n").slice(0, 3).join(" | ") ?? error.message}`); }
}
const ok = receipt => { assert.equal(receipt.ok, true, JSON.stringify(receipt)); return receipt; };
// the bus says when an agent turn closes; App hands that event to the window, where object-made.js reads it
const fresh = (initial = []) => { const f = objectsFixture(initial); f.ports.emitCommandEvent = detail => { if (detail?.type === "agent.turn.closed") turnClosed(detail.turnId); }; return f; };
const objects = f => f.objects.read();
const byId = (f, id) => objects(f).find(row => row.id === id);
const agentTurn = (f, turnId = crypto.randomUUID()) => {
	const run = (id, args) => f.run(id, args, "agent", { turnId });
	ok(run("agent.turn.begin", { turnId }));
	return { turnId, run, finish: () => ok(run("agent.turn.finish", { turnId })) };
};
const rowsRead = f => Object.fromEntries(f.binding.handlers.inspect_studio({ scope: "entities", limit: 32 }).entities.filter(row => row.kind === "object").map(row => [row.id, row.made]));
const documentRead = f => Object.fromEntries(f.binding.handlers.inspect_studio({ scope: "document", select: ["objects"] }).document.objects.map(row => [row.id, row.made]));

await check("a removed object's id is not given to the next object of its kind; undo and redo give the same ids back", () => {
	const f = fresh();
	const a = ok(f.run("object.add", { kind: "cube" })).affectedIds[0];
	const b = ok(f.run("object.add", { kind: "cube" })).affectedIds[0];
	assert.deepEqual([a, b], ["cube", "cube-2"]);
	ok(f.run("object.remove", { ids: [b] }));
	const c = ok(f.run("object.add", { kind: "cube" })).affectedIds[0];
	assert.equal(c, "cube-3", "cube-2 was removed: the new cube does not take its id");
	ok(f.run("edit.undo", {}));
	assert.equal(byId(f, c), undefined);
	const d = ok(f.run("object.add", { kind: "cube" })).affectedIds[0];
	assert.equal(d, "cube-4", "an undone object's id is not taken either");
	ok(f.run("edit.undo", {}));
	ok(f.run("edit.undo", {}));
	assert.ok(byId(f, b), "undo of the remove gives cube-2 back under its own id");
	ok(f.run("edit.redo", {}));
	assert.equal(byId(f, b), undefined);
	f.dispose();
});

await check("a loaded scene keeps its ids and its records read back byte for byte; a scene loaded again does not give a lost id away", () => {
	const f = fresh();
	const old = [createSceneObject("cube"), { ...createSceneObject("sphere"), id: "sphere-7", name: "Ball" }];
	f.objects.load(old);
	assert.deepEqual(objects(f).map(row => row.id), ["cube", "sphere-7"]);
	assert.equal(JSON.stringify(objects(f)), JSON.stringify(old.map(normalizeSceneObject)), "a record saved before made existed loads unchanged");
	const made = ok(f.run("object.add", { kind: "cube", note: "the table the two sit at" })).affectedIds[0];
	const row = byId(f, made);
	assert.equal(JSON.stringify(normalizeSceneObject(row)), JSON.stringify(row), "made and note survive a storage round trip");
	ok(f.run("object.remove", { ids: [made] }));
	const kept = structuredClone(objects(f));
	f.objects.load([]); // another scene is opened
	f.objects.load(kept); // and this one again
	assert.deepEqual(objects(f).map(row => row.id), ["cube", "sphere-7"]);
	assert.notEqual(ok(f.run("object.add", { kind: "cube" })).affectedIds[0], made, "the id it lost before the other scene was open is not given again");
	f.dispose();
});

await check("who made an object and in which agent turn, from the scene alone; a turn is not told what it made itself", () => {
	const f = fresh();
	const user = ok(f.run("object.add", { kind: "cube" })).affectedIds[0];
	assert.deepEqual(byId(f, user).made, { by: "user" });
	const ids = [];
	for (const k of [0, 1]) {
		const turn = agentTurn(f);
		const id = ok(turn.run("object.add", { kind: "sphere", name: `Ball ${k + 1}` })).affectedIds[0];
		ids.push(id);
		assert.deepEqual(byId(f, id).made, { by: "agent", turn: k + 1 }, "the record holds it from the write that made it");
		// read inside the turn that made it: its own object says nothing, every other says who and when
		assert.deepEqual(rowsRead(f), { [user]: "user", ...(k ? { [ids[0]]: "agent t1" } : {}), [id]: undefined });
		assert.deepEqual(documentRead(f), { [user]: { by: "user" }, ...(k ? { [ids[0]]: { by: "agent", turn: 1 } } : {}), [id]: undefined });
		turn.finish();
		assert.equal(madeText(byId(f, id).made), `agent t${k + 1}`, "told once the turn closed");
	}
	assert.deepEqual(rowsRead(f), { [user]: "user", [ids[0]]: "agent t1", [ids[1]]: "agent t2" });
	assert.deepEqual(documentRead(f), { [user]: { by: "user" }, [ids[0]]: { by: "agent", turn: 1 }, [ids[1]]: { by: "agent", turn: 2 } });
	const context = f.binding.handlers.read_studio_context({ host: f.host() });
	assert.deepEqual(context.entities.filter(row => row.kind === "object").map(row => row.made), ["user", "agent t1", "agent t2"]);
	f.dispose();
});

await check("an object sculpted in place and one re-sculpted stay the object they were", async () => {
	const f = fresh();
	const turn = agentTurn(f);
	const id = ok(turn.run("object.add", { kind: "cube", name: "Block", note: "the anvil" })).affectedIds[0];
	const recipe = { version: 1, parts: [{ id: "a", shape: "box", size: [0.4, 0.4, 0.4], position: [0, 0.2, 0] }] };
	ok(await turn.run("object.sculpt", { id, recipe }));
	assert.equal(byId(f, id).renderer, "sculpt");
	assert.deepEqual([byId(f, id).made, byId(f, id).note], [{ by: "agent", turn: 1 }, "the anvil"]);
	ok(await turn.run("object.sculpt", { id, edits: [{ set: "a", size: [0.5, 0.4, 0.4] }] }));
	assert.deepEqual([byId(f, id).made, byId(f, id).note], [{ by: "agent", turn: 1 }, "the anvil"]);
	turn.finish();
	f.dispose();
});

await check("a duplicate does not take its original's made or note", () => {
	const f = fresh();
	const id = ok(f.run("object.add", { kind: "cube", note: "a crate", made: { motion: "agent-1", prop: "crate" } })).affectedIds[0];
	assert.deepEqual(byId(f, id).made, { by: "user", motion: "agent-1", prop: "crate" });
	const copy = ok(f.run("object.duplicate", { objectId: id, copies: [{ x: 2, z: 0 }] })).affectedIds[0];
	assert.deepEqual(byId(f, copy).made, { by: "user" });
	assert.equal(byId(f, copy).note, undefined);
	f.dispose();
});

await check("a name that would make a handle ambiguous is refused to a model with what holds it, never to the user", () => {
	const f = fresh();
	const turn = agentTurn(f);
	const first = ok(turn.run("object.add", { kind: "cube", name: "Box A" })).affectedIds[0];
	const add = turn.run("object.add", { kind: "cube", name: "Box_A" });
	assert.equal(add.ok, false);
	assert.equal(add.code, "DUPLICATE_NAME");
	assert.equal(add.message, `The name "Box_A" is taken: ${first} is named "Box A" (the same but for spaces and marks); give another name or rename that one.`);
	assert.equal(turn.run("object.add", { kind: "cube", name: "Box A" }).message, `The name "Box A" is taken: ${first} is named "Box A"; give another name or rename that one.`);
	const other = ok(turn.run("object.add", { kind: "cube", name: "Bench" })).affectedIds[0];
	assert.equal(turn.run("object.rename", { id: other, name: "Box A" }).code, "DUPLICATE_NAME");
	ok(turn.run("object.rename", { id: other, name: "Bench" }));
	assert.equal(nameHolder(objects(f), "Bench", other), null);
	// names of another script that share only their digits are two names
	ok(turn.run("object.add", { kind: "cube", name: "의자 1" }));
	ok(turn.run("object.add", { kind: "cube", name: "책상 1" }));
	assert.equal(turn.run("object.add", { kind: "cube", name: "의자_1" }).code, "DUPLICATE_NAME");
	turn.finish();
	// the user's own hand: the Outliner's rename and a named add go through as before
	ok(f.objects.renameSceneObject(other, "Box A"));
	ok(f.run("object.add", { kind: "cube", name: "Box A" }));
	assert.equal(objects(f).filter(row => row.name === "Box A").length, 3);
	f.dispose();
});

await check("a removed group's parts stay at top level and the receipt says which, within its 240 characters", () => {
	const f = fresh();
	const root = ok(f.run("object.add", { kind: "empty", name: "Truck" })).affectedIds[0];
	const part = ok(f.run("object.add", { kind: "cube", name: "Wheel", parent: root })).affectedIds[0];
	const removed = ok(f.run("object.remove", { ids: [root] }));
	assert.equal(removed.summary, `Removed objects. The parts of a removed group stay at top level: ${part}.`);
	assert.equal(byId(f, part).parent, null);
	// twelve parts of long ids: as many as fit are named whole, the rest counted
	const set = ok(f.run("object.add", { kind: "empty", name: "Set" })).affectedIds[0], row = byId(f, part);
	const many = Array.from({ length: 12 }, (_, k) => ({ ...row, id: `a-long-object-id-that-a-copy-of-a-copy-can-carry-number-${k + 1}`, name: `Part ${k + 1}`, parent: set, x: k }));
	ok(f.run("objects.replace", { objects: [...objects(f), ...many] }));
	const summary = ok(f.run("object.remove", { ids: [set] })).summary;
	assert.ok(summary.length <= 240, `${summary.length} characters`);
	const named = summary.slice(summary.indexOf(": ") + 2, summary.lastIndexOf(" +")).split(", ");
	assert.deepEqual(named, many.slice(0, named.length).map(part => part.id), "every id it names is whole");
	assert.match(summary, new RegExp(` \\+${12 - named.length}\\.$`), "and the others are counted");
	f.dispose();
});

await check("a motion's mark is an argument of the engine's own callers: validated, not listed to a model", () => {
	const f = fresh();
	const listed = f.binding.handlers.inspect_studio({ scope: "actions", ids: ["object.add", "object.sculpt"] }).actions;
	for (const action of listed) {
		assert.equal(action.input.properties.made, undefined, `${action.id} lists no made`);
		assert.deepEqual(action.input.properties.note, { type: "string", maxLength: 120 }, `${action.id} lists note`);
	}
	const id = ok(f.run("object.add", { kind: "cube", name: "crate", made: { motion: "agent-a", prop: "crate" } }, "agent")).affectedIds[0];
	assert.deepEqual(byId(f, id).made, { by: "agent", motion: "agent-a", prop: "crate" });
	assert.equal(f.run("object.add", { kind: "cube", made: { motion: 7 } }, "agent").code, "INVALID_ARGUMENT");
	f.dispose();
});

if (failures) { console.log(`${failures} failed`); process.exit(1); }
console.log("all passed");
