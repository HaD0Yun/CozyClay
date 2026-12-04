// Box previs: the Studio agent's context says scene.form ("box"; absent reads as "human") and look "slab" on a box
// person. The context schema that admits both fields is src/studio-agent-protocol.js, changed on the agent lane
// (feat/box-previs-agent): this check passes once that lane is merged with the cast lane.
import assert from "node:assert/strict";
import { test } from "node:test";
import { PROXY_FIGURE_MODEL } from "../src/scenes.js";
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

test("a box project's context says form box and each box person's look; a raised one shows none", async () => {
	const f = boxFixture();
	try {
		ok(await f.run("project.new", { name: "Boxes", form: "box" }));
		ok(f.run("character.add", { character: { id: "box-a", x: 0, z: 0 } }));
		ok(f.run("character.add", { character: { id: "cap-a", model: PROXY_FIGURE_MODEL, x: 2, z: 0 } }));
		const context = f.binding.context();
		assert.equal(context.scene.form, "box");
		assert.equal(context.entities.find(row => row.id === "box-a").look, "slab");
		assert.equal(context.entities.find(row => row.id === "cap-a").look, undefined);
		ok(f.run("character.update", { characterId: "box-a", patch: { look: null } }));
		assert.equal(f.binding.context().entities.find(row => row.id === "box-a").look, undefined);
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
