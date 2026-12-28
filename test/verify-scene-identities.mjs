import assert from "node:assert/strict";
import { createSource } from "../src/scene-node/source.js";
import { sourceDefaults, sourceUpdate } from "../src/scene-node/source-update.js";
import { openSource, rememberSource, savedIdentities } from "../src/scene-node/source-session.js";
import { createSession } from "../src/scene-node/session.js";
import { readSceneDocument, serializeSceneDocument } from "../src/scenes.js";
import factory from "./fixtures/editor-scene.mjs";

const build = (factory, prior) => createSource(factory, "en", new Map(), prior);
const ship = build(factory);
const original = ship.createDocument();
const initial = original.scenes[0].objects[0];
const previous = sourceDefaults(original.scenes[0]);
const editor = createSession(original);
const clone = { ...initial, id: "manual-copy", ...ship.instances.duplicateFields(initial, [initial]) };
editor.edit(scene => ({ ...scene, objects: [{ ...initial, x: 16, rot: 73 }, clone] }));
const rename = args => {
	const next = factory(args);
	const root = next.scene.getObjectByName("ship");
	root.name = "freighter";
	delete root.userData.label;
	return next;
};
const next = build(rename, ship.identities);
const update = sourceUpdate(previous, next.createDocument().scenes[0]);
editor.store.rebase("project", update);
const [main, copy] = editor.scene().objects;
assert.deepEqual([main.id, main.name, main.x, main.rot], [initial.id, "freighter", 16, 73]);
assert.equal(next.instances.bindingFor(main), next.instances.bindingFor(copy));
assert.equal(next.instances.bindingFor(main).content.children[0].name, "freighter");
editor.undoScene();
assert.deepEqual(editor.scene().objects.map(o => [o.name, o.x]), [["freighter", 0]]);
editor.redoScene();
assert.equal(editor.scene().objects[0].rot, 73);
const saved = readSceneDocument(serializeSceneDocument(editor.read())).document;
assert.equal(saved.scenes[0].objects[1].sourceRoot, initial.id);
assert.equal(next.applies("source-unrelated", [main]), false);
console.log("PASS the ship keeps its hand transform, copies and undo history after a module rename");

const store = new Map();
globalThis.localStorage = { getItem: key => store.get(key) ?? null, setItem: (key, value) => store.set(key, value) };
function boot(source, revision) {
	source.template = source.createDocument();
	source.defaults = sourceDefaults(source.template.scenes[0]);
	source.revision = revision;
	source.startup = openSource(source, "ship-test");
}
boot(ship, "original");
rememberSource(ship, { ...original, scenes: [{ ...original.scenes[0], objects: [{ ...initial, rot: 73, x: 16 }] }] });
const restored = build(rename, savedIdentities("ship-test"));
boot(restored, "renamed");
assert.equal(restored.startup.document.scenes[0].objects[0].x, 16);
rememberSource(restored, restored.startup.document);
const reopened = build(rename, savedIdentities("ship-test"));
boot(reopened, "renamed");
const entry = reopened.startup.document.scenes[0].objects[0];
assert.ok(reopened.instances.bindingFor(entry));
assert.equal(entry.rot, 73);
assert.equal(savedIdentities("another-file"), undefined);
delete globalThis.localStorage;
console.log("PASS a rename while the editor was closed survives two reloads in its own storage scope");

const adopt = name => args => {
	const result = factory(args);
	const root = result.scene.getObjectByName("ship");
	root.userData.cozyId = "vessel";
	root.name = name;
	return result;
};
const keyed = build(adopt("ship"), ship.identities);
const rebuilt = build(adopt("cargo"), keyed.identities);
assert.equal(rebuilt.identities.roots[0].id, initial.id);
assert.equal(rebuilt.instances.bindingFor(main).content.children[0].name, "cargo");
keyed.dispose();
rebuilt.dispose();
console.log("PASS assigning a persistent key to a legacy object keeps its existing editor ID");

const model = (order, moved) => ({ scene, group, THREE: T }) => {
	for (const key of order) {
		const name = moved ? "new " + key : key;
		if (key === "first") group({ id: key, name });
		else {
			const root = new T.Group();
			root.userData.cozyId = key;
			root.name = name;
			scene.add(root);
		}
	}
	return { shot: () => [0, 0, 5, 0, 0, 0] };
};
const a = build(model(["first", "second"], false)), b = build(model(["second", "first"], true));
const doc = a.createDocument();
const defaults = sourceDefaults(doc.scenes[0]);
const [parent, child] = doc.scenes[0].objects;
Object.assign(parent, { name: "Hand name", x: 11 });
Object.assign(child, { parent: parent.id, rot: 73 });
const applied = sourceUpdate(defaults, b.createDocument().scenes[0])(doc);
const rows = applied.scenes[0].objects;
assert.equal(rows[0].name, "Hand name");
assert.equal(rows[0].x, 11);
assert.equal(rows[1].name, "new second");
assert.equal(rows[1].rot, 73);
assert.equal(rows[1].parent, rows[0].id);
assert.equal(b.instances.bindingFor(rows[0]).content.children[0].name, "new first");
assert.throws(() => build(({ group }) => {
	group({ name: "X", id: "one" });
	group({ name: "Y", id: "one" });
	return { shot: () => [0, 0, 3, 0, 0, 0] };
}), /Duplicate Three.js root ID/);
for (const s of [a, b, ship, next, restored, reopened]) s.dispose();
console.log("PASS explicit keys survive identical geometry, reordering and renaming while preserving parent links");
