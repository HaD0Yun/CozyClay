#!/usr/bin/env node
// The agent / MCP refusals behind most of studio:refused origin agent (#1426): each one now says what was wrong and
// what to send instead, takes the spelling it has one meaning for, or waits out a cause that clears by itself.
import assert from "node:assert/strict";
import { createCommandBus } from "../src/command-bus.js";
import { createStudioActionRegistry } from "../src/studio-actions.js";
import { arrangement, createStudioCommandJournal } from "../src/studio-agent-commands.js";
import { STUDIO_TOOL_SCHEMAS, StudioProtocolError, validateStudioSchema } from "../src/studio-agent-protocol.js";
import { uiOnlyRefusal } from "../src/ui-only-hints.js";
import { normalizeCharacterOps, normalizeFrameSubjects, normalizeObjectOps } from "../src/agent-arg-shapes.js";
import { frameSubject } from "../src/studio-frame-subject.js";
import { createCharacterEntry } from "../src/scenes.js";
import { cameraSubjectId, sendUntilReady } from "../src/mcp-live-retry.js";
import { register as registerCast } from "../src/commands/cast.js";
import { register as registerObjects } from "../src/commands/objects.js";

let passed = 0;
const check = (name, fn) => { fn(); passed++; console.log(`PASS ${name}`); };
const refusal = (schema, args) => { try { validateStudioSchema(schema, args, "INVALID_ARGUMENT", "$.args"); } catch (error) { return error; } assert.fail("expected a refusal"); };

// --- CAPABILITY_MISSING: a ui-only command an agent guessed names the agent-callable way ---
const identity = { workspaceId: "tab-7", documentEpoch: "doc-3", sceneId: "scene-main", sceneEpoch: "scene-open-4" };
const registry = createStudioActionRegistry();
const empty = { type: "object", properties: {}, required: [], additionalProperties: true };
for (const id of ["shot.placeCamera", "shot.clearKeys", "probe.uiOnly"]) registry.register({ id, label: id, kind: "mutation", undoDomain: "shot", input: empty, exposure: "ui-only", available: () => true, run: () => ({ affectedIds: [], summary: id }) });
const journal = createStudioCommandJournal({ host: identity });
const agent = () => ({ origin: "agent", commandId: crypto.randomUUID(), host: identity, expectedRevision: 1 });
const bus = createCommandBus({ registry, ports: { read: () => ({ host: identity, revision: 1, viewRevision: 0, busy: false, domainRevisions: {} }), journal: () => journal, remember: receipt => receipt } });
check("ui-only shot.placeCamera from an agent names frame_shot framing.exact", () => {
	const receipt = bus.run("shot.placeCamera", { x: 1 }, agent());
	assert.equal(receipt.ok, false); assert.equal(receipt.code, "CAPABILITY_MISSING");
	assert.match(receipt.message, /shot\.placeCamera is a Studio UI control/); assert.match(receipt.message, /shot\.frame.*framing\.exact/);
});
check("ui-only shot.clearKeys names patch_elements cameraKeys", () => assert.match(bus.run("shot.clearKeys", {}, agent()).message, /patch_elements.*cameraKeys: \[\.\.\.\]/));
check("an unlisted ui-only command points at the action list", () => assert.match(uiOnlyRefusal("probe.uiOnly"), /inspect_studio scope "actions"/));

// --- INVALID_ARGUMENT: a union of ops refuses with the fields of the variant its "op" names ---
check("a character update with a bad field lists the update fields, not create's", () => {
	const error = refusal(STUDIO_TOOL_SCHEMAS.arrange_characters, { ops: [{ op: "update", characterId: "c1", colour: "red" }] });
	assert.match(error.message, /unknown field "colour"; allowed: op, characterId, position/);
});
check("an object update with rotation lists rotationDeg", () => {
	const error = refusal(STUDIO_TOOL_SCHEMAS.arrange_objects, { ops: [{ op: "update", id: "o1", rotation: { x: 0, y: 90, z: 0 } }] });
	assert.match(error.message, /unknown field "rotation"; allowed: op, id, position, facing, rotationDeg/);
	assert.equal(error.details.path, "$.args.ops[0]");
});

// --- argument shapes with one meaning are taken ---
check("character op id is its characterId; a bare floor point is position.world", () => {
	const args = normalizeCharacterOps({ ops: [{ op: "update", id: "c1", position: { x: 1, z: 2 } }, { op: "remove", id: "c2" }, { op: "create", name: "Bob", position: { x: 0, y: 0, z: 3 } }] });
	assert.deepEqual(args.ops, [{ op: "update", characterId: "c1", position: { world: { x: 1, y: 0, z: 2 } } }, { op: "remove", characterId: "c2" }, { op: "create", name: "Bob", position: { world: { x: 0, y: 0, z: 3 } } }]);
	validateStudioSchema(STUDIO_TOOL_SCHEMAS.arrange_characters, args, "INVALID_ARGUMENT", "$.args");
});
check("object ops keep id and take a bare position", () => {
	const args = normalizeObjectOps({ ops: [{ op: "update", id: "o1", position: { x: 1, y: 0.5, z: 2 } }] });
	assert.deepEqual(args.ops[0], { op: "update", id: "o1", position: { world: { x: 1, y: 0.5, z: 2 } } });
	validateStudioSchema(STUDIO_TOOL_SCHEMAS.arrange_objects, args, "INVALID_ARGUMENT", "$.args");
});
check("well-formed and ambiguous args pass through untouched", () => {
	const good = { ops: [{ op: "update", characterId: "c1", position: { relativeTo: "c2", basis: "world", side: "left", gapM: 1, support: "floor" } }] };
	assert.equal(normalizeCharacterOps(good), good);
	const odd = { ops: [{ op: "update", id: "o1", position: { x: 1, z: 2, w: 3 } }] };
	assert.equal(normalizeObjectOps(odd), odd);
});
check("frame_shot subjectIds as rows { id } or one id become the id list", () => {
	const framing = { intent: { size: "medium shot" } };
	const rows = normalizeFrameSubjects({ subjectIds: [{ id: "c1", kind: "character", name: "Ann" }, "c2"], framing });
	assert.deepEqual(rows.subjectIds, ["c1", "c2"]);
	assert.deepEqual(normalizeFrameSubjects({ subjectIds: "c1", framing }).subjectIds, ["c1"]);
	validateStudioSchema(STUDIO_TOOL_SCHEMAS.frame_shot, rows, "INVALID_ARGUMENT", "$.args");
});

check("characters.arrange and objects.arrange take those spellings before validation", () => {
	const entries = new Map(), capture = { register: entry => entries.set(entry.id, entry), registerToolAlias() {}, state: () => ({}) };
	const ports = { storeDomain: () => null, state: () => ({ objects: [], characters: [] }) };
	registerCast(capture, ports); registerObjects(capture, ports);
	assert.equal(entries.get("characters.arrange").normalizeArgs, normalizeCharacterOps);
	assert.equal(entries.get("objects.arrange").normalizeArgs, normalizeObjectOps);
});

// --- TARGET_NOT_READY that clears by itself is marked transient (the sidecar and MCP wait it out) ---
check("frame_shot before the shot camera mounts is transient", () => {
	try { frameSubject("c1", { characters: [{ id: "c1" }], camera: null, filmback: null }, {}); assert.fail("expected"); }
	catch (error) { assert.equal(error.code, "TARGET_NOT_READY"); assert.equal(error.details.transient, true); }
});
check("arranging a character whose body has no bounds yet is transient", () => {
	const c1 = createCharacterEntry({ id: "c1", x: 0, z: 0 }, 0);
	const before = { characters: [c1], objects: [], frame: 0, frameCount: 48, activeCharacterId: "c1", camera: null };
	try { arrangement({ name: "arrange_characters", args: { ops: [{ op: "update", characterId: "c1", position: { world: { x: 1, y: 0, z: 0 } } }] } }, before, { bounds: () => null }); assert.fail("expected"); }
	catch (error) { assert.ok(error instanceof StudioProtocolError); assert.equal(error.code, "TARGET_NOT_READY"); assert.equal(error.details.transient, true); assert.match(error.message, /wait a moment and send the same command again/); }
});

// --- MCP: wait out a transient refusal; never send subjectIds [null] ---
const notReady = { ok: false, code: "TARGET_NOT_READY", message: "still loading.", recovery: { action: "retry", retryAllowed: true } };
const run = async (answers, fixedId, maxMs) => {
	const ids = [], slept = []; let n = 0;
	const receipt = await sendUntilReady(async id => { ids.push(id); return answers[Math.min(n++, answers.length - 1)]; }, fixedId, { newId: () => `cmd-${ids.length}`, sleep: async ms => { slept.push(ms); }, maxMs });
	return { receipt, ids, slept };
};
const awaited = await run([notReady, notReady, { ok: true, warnings: [] }]);
check("MCP re-sends a transient TARGET_NOT_READY under fresh ids until it lands", () => {
	assert.equal(awaited.receipt.ok, true); assert.deepEqual(awaited.ids, ["cmd-0", "cmd-1", "cmd-2"]); assert.deepEqual(awaited.slept, [250, 500]);
	assert.equal(awaited.receipt.warnings[0].code, "NOT_READY_WAITED");
});
const bounded = await run([notReady], undefined, 1000);
check("MCP stops at the bound and says how long it waited", () => { assert.equal(bounded.receipt.ok, false); assert.match(bounded.receipt.message, /Waited 750 ms .* still not ready/); });
const lasting = await run([{ ...notReady, recovery: { action: "inspect", retryAllowed: false } }]);
check("a lasting refusal is sent once", () => { assert.equal(lasting.ids.length, 1); });
const own = await run([notReady], "mine");
check("a caller's own commandId is sent once", () => { assert.deepEqual(own.ids, ["mine"]); });
check("set_camera's subject: focus, active, first character, else a clear refusal", () => {
	assert.equal(cameraSubjectId("c9", { activeCharacterId: "c1" }), "c9");
	assert.equal(cameraSubjectId(null, { activeCharacterId: "c1" }), "c1");
	assert.equal(cameraSubjectId(null, { activeCharacterId: null, entities: [{ id: "o1", kind: "object" }, { id: "c2", kind: "character" }] }), "c2");
	assert.throws(() => cameraSubjectId(null, { activeCharacterId: null, entities: [{ id: "o1", kind: "object" }] }), /add one first \(add_character\)/);
});

console.log(`agent refusals: ${passed}/${passed} passed`);
