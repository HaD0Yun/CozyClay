#!/usr/bin/env node
// The words the Studio agent reads about a moving camera (#1453): a shot whose subjects travel is framed with the travelling
// camera (frame_shot over: "travel") unless the user asks for a still one, a rail's argument shape is the one its schema takes,
// nothing tells the agent to leave camera moves out, and what frame_shot says about a rail shot is what it does.
import assert from "node:assert/strict";
import { STUDIO_SYSTEM_PROMPT } from "../bin/agent/studio-prompt.mjs";
import { lowvisStudioPrompt } from "../bin/agent/studio-prompt-lowvis.mjs";
import { GUIDES } from "../bin/agent/studio-guides.mjs";
import { STUDIO_ACTIONS } from "../src/studio-actions.js";
import { STUDIO_TOOL_SCHEMAS, validateStudioSchema } from "../src/studio-agent-protocol.js";
import { declarations } from "../src/commands/shot.js";

// under the lowvis engine the camera's words are its guide (studio-guides.mjs), read with the work
const lowvis = lowvisStudioPrompt(STUDIO_SYSTEM_PROMPT, { motion: true });
for (const [name, text, camera] of [["old engine", STUDIO_SYSTEM_PROMPT, STUDIO_SYSTEM_PROMPT], ["lowvis engine", lowvis, GUIDES.camera]]) {
	assert.equal(text.includes("camera moves the request never states") || camera.includes("camera moves the request never states"), false, `${name}: no instruction to leave camera moves out`);
	assert.ok(text.includes("OMIT without asking or guessing: dialogue timing, director intent and walk paths."), name);
	assert.ok(camera.includes('A shot whose subjects travel is framed with frame_shot { over: "travel" } (a rail that travels with them) unless the user asks for a still camera; over: "shot" holds one camera for subjects that stay in place. Any other move is one shot.setCameraRail { points: 2-6 floor marks { x, z },'), name);
}
assert.ok(lowvis.includes('read one ahead with ids: ["guide.build"], ["guide.light"] or ["guide.camera"].'), "the lowvis prompt says how the camera guide is read");

// The prompt's { x, z } is the rail schema's floor mark: a mark with y is refused and the refusal names the field.
const rail = STUDIO_ACTIONS.find(action => action.id === "shot.setCameraRail");
assert.deepEqual(validateStudioSchema(rail.input, { shotId: "shot-1", points: [{ x: 0, z: 0 }, { x: 2, z: 1 }] }).points, [{ x: 0, z: 0 }, { x: 2, z: 1 }]);
assert.throws(() => validateStudioSchema(rail.input, { shotId: "shot-1", points: [{ x: 0, y: 0, z: 0 }, { x: 2, y: 0, z: 1 }] }), error => error.code === "INVALID_ARGUMENT" && /\$\.points\[0\] has unknown field "y"; allowed: x, z\./.test(error.message));
// null clears aimHeight as it clears aim and lens, and the description says so.
assert.equal(validateStudioSchema(rail.input, { shotId: "shot-1", points: [{ x: 0, z: 0 }, { x: 2, z: 1 }], aimHeight: null }).aimHeight, null);
assert.ok(rail.description.includes("1.6 for faces; null puts it back on the chest."));

// frame_shot's over takes travel beside shot, both with an intent; every earlier call stays valid.
const frame = STUDIO_TOOL_SCHEMAS.frame_shot, intent = { size: "wide shot", level: "eye", view: "profile", side: "left" };
assert.deepEqual(frame.properties.over.enum, ["shot", "travel"]);
assert.match(frame.properties.over.description, /travel lays a rail that travels with the subjects at that level, view and side \(taken from their direction of travel\) and that size \(no tighter than holds their whole bodies\); subjects that stay in a held frame are held/);
for (const over of [undefined, "shot", "travel"]) assert.equal(validateStudioSchema(frame, { subjectIds: ["a"], framing: { intent }, ...(over ? { over } : {}) }).over, over);
assert.throws(() => validateStudioSchema(frame, { subjectIds: ["a"], framing: { intent }, over: "follow" }), error => error.code === "INVALID_ARGUMENT");
const byId = Object.fromEntries(declarations.map(row => [row.id, row]));
for (const id of ["shot.setCameraRail", "shot.setCameraMode", "shot.frame"]) assert.notEqual(byId[id].exposure, "ui-only", id);
assert.ok(byId["shot.frame"].description.includes("On a rail shot this puts the shot back on camera keys and keeps the rail (shot.setCameraMode rail rides it again)."));
assert.ok(byId["shot.frame"].description.includes('over: "travel" lays a rail that travels with the subjects (held when they stay in a held frame) and answers checks.travel over its frames.'));
console.log("PASS camera rail words: travel beside the held fit, { x, z } marks as the schema takes them, no leave-out instruction, rail kept on reframing");
