#!/usr/bin/env node
// src/schema-union.js: a union answers and refuses as when it tries every branch. A value surely fails a branch of
// another type, constant or (closed object) required constant field; the remaining branches decide when exactly one
// matches; none or several matching leaves the answer to the full union (validateStudioSchema), whose refusal names
// the deepest path as before.
import assert from "node:assert/strict";
import { firstLikely, surelyFails } from "../src/schema-union.js";
import { StudioProtocolError, StudioSchemas, validateStudioSchema } from "../src/studio-agent-protocol.js";

assert.equal(surelyFails({ type: "null" }, 1), true);
assert.equal(surelyFails({ type: "number" }, 1), false);
assert.equal(surelyFails({ type: "integer" }, 1.5), false, "a number may still fail as an integer: not skipped");
assert.equal(surelyFails({ const: "a" }, "b"), true);
const variant = { type: "object", properties: { status: { const: "applied" }, n: { type: "number" } }, required: ["status"], additionalProperties: false };
assert.equal(surelyFails(variant, { status: "noop" }), true);
assert.equal(surelyFails(variant, { n: 1 }), true, "a missing required constant fails");
assert.equal(surelyFails({ ...variant, additionalProperties: true }, { status: "noop" }), false, "an open object is not skipped");
assert.equal(surelyFails({ oneOf: [variant] }, null), false, "a nested union is always tried");
const tried = [];
const validate = branch => { tried.push(branch); return validateStudioSchema(branch, { status: "applied", n: 2 }); };
assert.deepEqual(firstLikely([{ type: "null" }, variant, { type: "string" }], { status: "applied", n: 2 }, validate, StudioProtocolError), { value: { status: "applied", n: 2 } });
assert.deepEqual(tried, [variant], "only the branch the value does not surely fail is tried");
assert.equal(firstLikely([variant, variant], { status: "applied" }, b => validateStudioSchema(b, { status: "applied" }), StudioProtocolError), null, "two matches: the full union decides");
assert.equal(firstLikely([{ type: "number" }, { type: "number", minimum: 0 }], 5, b => validateStudioSchema(b, 5), StudioProtocolError), null, "no branch skipped: the full union decides");
assert.deepEqual(firstLikely([variant, { type: "number" }], 5, b => validateStudioSchema(b, 5), StudioProtocolError), { value: 5 }, "the object branch is skipped, the number branch answers");
// a refusal through a union is the same with and without the skip (the full union gives it)
for (const value of [{ x: 1, y: "no", z: 0 }, null, { kind: "object" }]) {
	let message = null;
	try { validateStudioSchema({ oneOf: [StudioSchemas.Vec3, { type: "null" }] }, value); } catch (error) { message = error.message; }
	if (value !== null) assert.match(message ?? "", /\$/, `refused with a path: ${JSON.stringify(value)}`);
}
console.log("PASS verify-schema-union");
