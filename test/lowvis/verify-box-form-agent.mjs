#!/usr/bin/env node
// Box previs, the agent's side (src/scene-form.js): the context and the cast actions carry form and look, only the user
// raises a box person (slab -> launch look), the agent may lower one, and the lowvis prompt states the box form.
import assert from "node:assert/strict";
import * as protocol from "../../src/studio-agent-protocol.js";
import { contextFixture } from "../verify-studio-agent-protocol.mjs";
import { register as registerCast, declarations, BOX_RAISE_REFUSAL } from "../../src/commands/cast.js";
import { studioSystemPrompt } from "../../bin/agent/studio-motion-reference.mjs";
import { BOX_FORM_PARAGRAPH } from "../../bin/agent/studio-prompt-lowvis.mjs";
import { STUDIO_SYSTEM_PROMPT } from "../../bin/agent/studio-prompt.mjs";
import { turnAgentView } from "../../bin/agent/agent-view.mjs";

const rejects = (fn, code) => assert.throws(fn, error => error?.code === code);

// --- schemas ---
{
	const value = contextFixture();
	value.scene.form = "box"; value.entities[0].look = "slab";
	const accepted = protocol.validateStudioContext(value);
	assert.equal(accepted.scene.form, "box");
	assert.equal(accepted.entities[0].look, "slab");
	assert.equal(protocol.validateStudioContext(contextFixture()).scene.form, undefined, "form stays optional");
	for (const mutate of [c => { c.scene.form = "clay"; }, c => { c.entities[0].look = "cube"; }, c => { c.entities[0].look = null; }]) {
		const invalid = contextFixture(); mutate(invalid);
		rejects(() => protocol.validateStudioContext(invalid), "INVALID_CONTEXT");
	}
	const input = id => declarations.find(row => row.id === id).input;
	protocol.validateStudioSchema(input("character.add"), { character: { look: "slab", x: 1 } });
	protocol.validateStudioSchema(input("character.add"), { character: { look: null } });
	protocol.validateStudioSchema(input("character.update"), { characterId: "c1", patch: { look: "slab" } });
	protocol.validateStudioSchema(input("character.update"), { characterId: "c1", patch: { look: null } });
	rejects(() => protocol.validateStudioSchema(input("character.add"), { character: { look: "cube" } }), "INVALID_ARGUMENT");
	rejects(() => protocol.validateStudioSchema(input("character.update"), { characterId: "c1", patch: { look: "human" } }), "INVALID_ARGUMENT");
	console.log("PASS the context carries scene.form and a character's look; character.add / update take look slab or null and refuse another");
}

// --- the refusal ---
function stage(form, rows) {
	let cast = rows.map(row => ({ ...row }));
	const owner = { read: () => cast, write: next => { cast = typeof next === "function" ? next(cast) : next; }, update: (id, patch) => { cast = cast.map(row => (row.id === id ? { ...row, ...patch } : row)); }, poses: () => [], applyPose() {} };
	const ports = { storeDomain: name => (name === "cast" ? owner : name === "scenes" ? { metadata: () => ({ form }) } : null), state: () => ({ objects: [], characters: cast, activeSceneId: "s1" }) };
	const entries = new Map();
	registerCast({ register: entry => entries.set(entry.id, entry), registerToolAlias() {} }, ports);
	return { run: (id, args, origin) => entries.get(id).run(args, { origin }), cast: () => cast };
}
const refusedWith = fn => assert.throws(fn, error => error?.code === "INVALID_ARGUMENT" && error.message === BOX_RAISE_REFUSAL.en);
{
	const boxed = () => stage("box", [{ id: "c1", model: "x-bot-tpose", look: "slab" }, { id: "c2", model: "x-bot-tpose", look: null }]);
	let scene = boxed();
	refusedWith(() => scene.run("character.update", { characterId: "c1", patch: { look: null } }, "agent"));
	refusedWith(() => scene.run("character.set", { id: "c1", set: { look: null } }, "agent"));
	assert.equal(scene.cast()[0].look, "slab", "the refused raise changed nothing");
	// another field that would draw a box person otherwise is a raise too: the old Y Bot model takes no look
	refusedWith(() => scene.run("character.update", { characterId: "c1", patch: { model: "y-bot-tpose" } }, "agent"));
	assert.equal(scene.cast()[0].model, "x-bot-tpose", "the refused model swap changed nothing");
	scene.run("character.update", { characterId: "c1", patch: { x: 1 } }, "agent");
	assert.equal(scene.cast()[0].look, "slab", "an edit that keeps the box passes");
	scene.run("character.update", { characterId: "c1", patch: { look: null } }, "ui");
	assert.equal(scene.cast()[0].look, null, "the user raises");
	scene = boxed();
	scene.run("character.update", { characterId: "c2", patch: { look: "slab" } }, "agent");
	assert.equal(scene.cast()[1].look, "slab", "the agent lowers");
	scene.run("character.update", { characterId: "c1", patch: { look: "slab" } }, "agent");
	refusedWith(() => scene.run("character.add", { character: { look: null } }, "agent"));
	scene.run("character.add", { character: { look: null } }, "ui");
	scene.run("character.add", { character: { look: "slab", id: "c4" } }, "agent");
	scene.run("character.add", { character: { id: "c5" } }, "agent");
	assert.equal(scene.cast().length, 5, "a ui add with look null, an agent add with look slab and one with none went in");
	const human = stage("human", [{ id: "h1", model: "x-bot-tpose", look: null }]);
	human.run("character.add", { character: { look: null, id: "h2" } }, "agent");
	assert.equal(human.cast().length, 2, "look null is the human project's own look");
	assert.match(BOX_RAISE_REFUSAL.en, /raised to the human form by the user in the Studio \(the Form control in the character.s Inspector\), not by the agent/);
	assert.ok(BOX_RAISE_REFUSAL.ko && BOX_RAISE_REFUSAL.zh);
	console.log("PASS an agent raise (update, set, add look null in a box project) is refused; the ui raises, the agent lowers and adds box people");
}

// --- the prompt and the agent's view ---
{
	for (const motion of [true, false]) for (const background of [true, false]) {
		const text = await studioSystemPrompt({ engine: "lowvis", motion, background });
		assert.equal(text.split(BOX_FORM_PARAGRAPH).length, 2, "the box form paragraph once");
		assert.doesNotMatch(text.replace(BOX_FORM_PARAGRAPH, ""), /capsule|proxy|hybrid|cast style|castStyle/i, "capsule figures are named only in the box form paragraph");
	}
	assert.equal(STUDIO_SYSTEM_PROMPT.includes("Box form"), false, "the old prompt has none");
	assert.equal((await studioSystemPrompt({ engine: "old" })).includes(BOX_FORM_PARAGRAPH), false);
	assert.match(BOX_FORM_PARAGRAPH, /scene\.form "box" marks a box project \(absent: a human project\)/);
	assert.match(BOX_FORM_PARAGRAPH, /model: \\"proxy-figure\\"|model: "proxy-figure"/);
	assert.match(BOX_FORM_PARAGRAPH, /no body motion and no motion tool/);
	assert.match(BOX_FORM_PARAGRAPH, /a pin's posture holds from its frame until a later pin names another/);
	assert.match(BOX_FORM_PARAGRAPH, /say in the reply that the box form does not show that action/);
	assert.match(BOX_FORM_PARAGRAPH, /one flat, tall, solid-colour box the size of a person, with no limbs, head or face/);
	assert.match(BOX_FORM_PARAGRAPH, /plain solid-colour blocks \(object\.sculpt with box parts\).*unless the user asks for detail/);
	const value = { context: { scene: { name: "s", form: "box", castStyle: "rig" }, entities: [{ kind: "character", id: "c1", characterKind: "rig", look: "slab" }] } };
	turnAgentView({ env: {}, value, current: {}, invoke: async () => ({}) });
	assert.equal(value.context.scene.form, "box", "the agent sees the form");
	assert.equal(value.context.scene.castStyle, undefined, "and not the cast style");
	assert.equal(value.context.entities[0].look, "slab");
	const rows = [{ id: "character.add", input: { type: "object", properties: { character: { type: "object", properties: { posture: { type: "string" }, model: { enum: ["x-bot-tpose", "proxy-figure"] } } } } } }];
	const boxed = { context: { scene: { form: "box" }, actionIndex: structuredClone(rows), entities: [] } };
	const boxView = turnAgentView({ env: {}, value: boxed, current: {}, invoke: async () => ({}) });
	assert.ok(boxed.context.actionIndex[0].input.properties.character.properties.posture, "a box project keeps posture in view");
	const human = { context: { scene: {}, actionIndex: structuredClone(rows), entities: [] } };
	const humanView = turnAgentView({ env: {}, value: human, current: {}, invoke: async () => ({}) });
	assert.equal(human.context.actionIndex[0].input.properties.character.properties.posture, undefined, "a human project hides it");
	const tool = { name: "run_action", handler: async () => ({ ok: true }) };
	const add = { action: "character.add", args: { character: { model: "proxy-figure" } } };
	assert.deepEqual(await boxView.tools([tool])[0].handler(add), { ok: true });
	await assert.rejects(humanView.tools([tool])[0].handler(add), /rig figures only/);
	console.log("PASS the lowvis prompt states the box form once; a box project opens the capsule figure to the agent, a human project does not");
}
