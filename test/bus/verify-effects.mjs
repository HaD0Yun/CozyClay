#!/usr/bin/env node
// Effects (src/effects/): the object.effect record and the agent readback. The particle simulation is the kernel's
// (crate cc-gpu effects.rs, checked there); the readback asks the viewport module (src/kernel/stage-kernel.js).
import assert from "node:assert/strict";
import { createSceneObject, normalizeSceneObject, OBJECT_LIBRARY, OBJECT_MENU_ENTRIES } from "../../src/kernel/doc-store.js";
import { studioObjectCatalogue } from "../../src/studio-agent-commands.js";
import { EFFECT_PRESETS, EFFECT_VALUE_SCHEMA, effectPresetSet, normalizeEffect } from "../../src/effects/effect-record.js";
import { withEffectState } from "../../src/kernel/stage-kernel.js";
import { elementByPath } from "../../src/studio-elements.js";
import { patchValueSchema, validateStudioSchema } from "../../src/studio-agent-protocol.js";

const effect = (id, effectValue, extra = {}) => normalizeSceneObject({ ...createSceneObject("effect", []), id, name: id, ...extra, effect: effectValue });

// --- The record -----------------------------------------------------------
assert.ok(!OBJECT_LIBRARY.some((entry) => entry.kind === "effect"), "the sized library stays sized (an effect is zero-size, like an empty)");
assert.ok(OBJECT_MENU_ENTRIES.some((entry) => entry.kind === "effect"), "effect is in the create menu");
assert.ok(studioObjectCatalogue().objects.some((row) => row.kind === "effect"), "inspect_studio { scope: catalogue } lists the effect kind");
const created = createSceneObject("effect", []);
assert.equal(created.renderer, "effect");
assert.deepEqual(created.effect, normalizeEffect({ preset: "smoke" }), "a new effect carries the merged smoke preset");
assert.deepEqual(created.footprint, { width: 0, depth: 0 }, "an effect has no body to collide with");
const fire = normalizeEffect({ preset: "fire", rate: 12, wind: { x: 1 } });
assert.equal(fire.rate, 12, "an explicit field overrides the preset");
assert.equal(fire.additive, true, "fire is additive");
assert.deepEqual(fire.wind, { x: 1, y: 0, z: 0 }, "a partial vector keeps the preset's other axes");
assert.equal(fire.life, EFFECT_PRESETS.fire.life, "unset fields take the preset's numbers");
assert.equal(normalizeEffect({ preset: "nope", rate: 1e9, opacity: -1, color: "#ABC" }).rate, 2000, "rate is clamped");
assert.deepEqual([normalizeEffect({ preset: "nope" }).preset, normalizeEffect({ opacity: -1 }).opacity, normalizeEffect({ color: "#ABC" }).color], ["smoke", 0, "#aabbcc"]);
assert.equal(normalizeSceneObject({ ...createSceneObject("cube", []), effect: { preset: "fire" } }).effect, undefined, "only effect records carry an effect");
assert.equal(normalizeSceneObject(created).effect.preset, "smoke", "a stored effect survives a reload");
// object.set merges a set onto the record, so a NEW preset is written out in full first.
const smokeRow = effect("tip", { preset: "smoke", seed: 7 });
const switched = effectPresetSet({ id: "tip", set: { effect: { preset: "fire", rate: 40 } } }, [smokeRow]).set.effect;
assert.deepEqual(normalizeEffect({ ...smokeRow.effect, ...switched }), normalizeEffect({ preset: "fire", rate: 40, seed: 7 }), "switching preset loads its defaults, keeps the seed and the given fields");
const same = { id: "tip", set: { effect: { preset: "smoke", rate: 9 } } };
assert.equal(effectPresetSet(same, [smokeRow]), same, "the same preset merges as an ordinary set");
// The agent-facing declaration carries a value schema the patch path validates against.
assert.equal(elementByPath("object.effect").type, "object");
assert.ok(elementByPath("object.renderer").enum.includes("effect"));
assert.equal(patchValueSchema(elementByPath("object.effect")), EFFECT_VALUE_SCHEMA);
validateStudioSchema(EFFECT_VALUE_SCHEMA, { preset: "rain", area: { x: 4 }, wind: { x: 0.5, y: 0, z: 0 } });
assert.throws(() => validateStudioSchema(EFFECT_VALUE_SCHEMA, { preset: "rain", sparkle: 1 }));

// --- The readback ----------------------------------------------------------------
const objects = [effect("smoke", { preset: "smoke" }, { x: -1, y: 1, z: 0 }), normalizeSceneObject({ ...createSceneObject("cube", []), id: "box" })];
const state = withEffectState({ id: "smoke", renderer: "effect" }, 40, objects).effect;
assert.equal(state.frame, 40);
assert.deepEqual(state.emitter, [-1, 1, 0], "the emitter stands where its record does");
assert.ok(state.alive > 0 && state.bounds.min[1] >= 0.9, "a smoke emitter has particles in the air at frame 40");
const cube = { id: "box", renderer: "cube" };
assert.equal(withEffectState(cube, 40, objects), cube, "other rows are untouched");
console.log("effects: record and readback ok");
