// Box previs: the Studio agent's context says scene.form ("box"; absent reads as "human") and look "slab" on a box
// person. The context schema that admits both fields is src/studio-agent-protocol.js, changed on the agent lane
// (feat/box-previs-agent): this check passes once that lane is merged with the cast lane.
import assert from "node:assert/strict";
import { test } from "node:test";
import { castFixture } from "./bus/cast-fixture.mjs";
import { projectFixture } from "./bus/project-fixture.mjs";

const ok = receipt => { assert.equal(receipt.ok, true, JSON.stringify(receipt)); return receipt; };
// App's readStudioState reads the form from scenesDomain.metadata(); the binding fixture hands App's functions its own
// scope as scenesDomain, so that scope reads the project fixture's metadata.
const boxFixture = () => {
	const f = castFixture(projectFixture());
	f.scope.metadata = () => f.project.metadata();
	return f;
};

test("a box project's context says form box; its people are capsule figures (characterKind proxy)", async () => {
	const f = boxFixture();
	try {
		ok(await f.run("project.new", { name: "Boxes", form: "box" }));
		ok(f.run("character.add", { character: { id: "box-a", x: 0, z: 0 } }));
		const context = f.binding.context();
		assert.equal(context.scene.form, "box");
		assert.equal(context.entities.find(row => row.id === "box-a").characterKind, "proxy");
	} finally { f.dispose?.(); }
});

test("a human project's context leaves form out", async () => {
	const f = boxFixture();
	try {
		ok(await f.run("project.new", { name: "People" }));
		ok(f.run("character.add", { character: { id: "man", x: 0, z: 0 } }));
		const context = f.binding.context();
		assert.equal(context.scene.form, undefined);
		assert.equal(context.entities.find(row => row.id === "man").look, undefined);
	} finally { f.dispose?.(); }
});
