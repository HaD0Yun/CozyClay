// The box project's scene script (bin/agent/box-script.mjs) and its eval (bin/agent/box-script-tools.mjs) against a fake
// Studio: the actions one script turns into, one step that goes back whole on a refused line, and the delta-first answer.
import assert from "node:assert/strict";
import { runScript, thingRecipe } from "../../bin/agent/box-script.mjs";
import { createBoxScriptTools } from "../../bin/agent/box-script-tools.mjs";

// the language
const r = runScript(`
def seat(x, z, f=0) = group(box(0.45, 0.45, 0.45), box(0.45, 0.5, 0.06, at=(0, 0.45, -0.2))) | at(x, z) | turn(f)
table = box(0.7, 0.74, 0.7, at=(-2.8, -0.3), color="#8a5a3c")
cup = box(0.08, 0.1, 0.08) | on(table)
a = seat(-2.8, -0.95)
ana = person(stand, at=(2, -4))
  | pin(30, (2, -2.4))
  | pin(116, a, sit, face=0)
s1 = shot(0, 120, subjects=[ana], size=wide)
`);
assert.deepEqual([...r.decls.keys()], ["table", "cup", "a", "ana", "s1"]);
assert.equal(r.decls.get("cup").value.at.y, 0.74, "on() rests the cup on the table's top");
assert.deepEqual(r.decls.get("ana").value.pins[1], { frame: 116, x: -2.8, z: -0.95, posture: "sit", face: 0 }, "a pin at a thing takes its spot");
assert.equal(r.decls.get("s1").value.intent.size, "wide shot");
assert.equal(thingRecipe(r.decls.get("a").value).parts.length, 2);
assert.throws(() => runScript("x = box(1, 1)"), e => e.line === 1);

// the eval against a fake Studio
const log = [];
let n = 0, rev = 1, failOn = null;
const scene = new Map([["char-1", { id: "char-1", kind: "character" }]]);
const invoke = async (name, args) => {
	log.push([name, args?.action ?? null]);
	if (name === "inspect_studio") return { entities: args.ids ? args.ids.map(id => ({ id, boxFacts: id === "char-1" ? [{ kind: "support", text: "frames 112-116 sitting: the seat carries 40%" }] : [] })) : [...scene.values()] };
	if (name === "verify_result") return { checks: { framing: { derivedSize: "wide shot", issueFrames: [] } } };
	if (name === "undo_edit") { rev++; return { ok: true }; }
	if (name === "operate_studio") return { ok: true };
	const receipt = ids => ({ ok: true, status: "completed", receiptId: `r${++n}`, revision: { before: rev, after: ++rev }, affectedIds: ids });
	if (failOn && args?.action === failOn) throw Object.assign(new Error("Pins sit at least 8 frames apart"), { code: "INVALID_ARGUMENT" });
	if (args?.action === "object.sculpt") { const id = args.args.id ?? `sculpt-${n}`; scene.set(id, { id, kind: "object" }); return { ...receipt([id]), summary: "Sculpted x: Box check: no floating, hidden or below-floor parts. Spans x 0..1 m." }; }
	if (args?.action === "shot.create") { const id = `shot-${n}`; return receipt([id, `camera-key-${n}`]); }
	if (args?.action === "character.add") { const id = `character-${n}`; scene.set(id, { id, kind: "character" }); return receipt([id]); }
	return receipt([]);
};
let rolled = 0;
const transaction = { mark: async () => ({ ok: true }), rollback: async () => { rolled++; return { ok: true }; } };
const [evalTool, inspectTool, txTool] = createBoxScriptTools({ invoke, resolveImage: async () => null, transaction, key: "t1" });
const code = `table = box(0.7, 0.74, 0.7, at=(-2.8, -0.3))\nana = person(stand, at=(2, -4)) | pin(30, (2, -2.4)) | pin(116, table, sit)\nben = person(at=(1, -4))\ns1 = shot(0, 120, subjects=[ana, ben], size=wide)`;
const first = await evalTool.execute("c1", { code });
const text = first.content[0].text;
assert.match(text, /^ok .*\+table \+ana \+ben \+s1/, text);
assert.match(text, /ana f112-116 sitting: the seat carries 40%/, "a measured note comes in the same answer");
assert.ok(log.some(([name, action]) => action === "character.set"), "the first person takes the stage's unnamed character");
assert.ok(log.some(([name, action]) => action === "character.add"), "the second is added");
// the same script again: nothing changes, the note that stands is counted, not repeated
log.length = 0;
const again = (await evalTool.execute("c2", { code })).content[0].text;
assert.match(again, /no change \(4 unchanged\)/, again);
assert.match(again, /1 earlier note still stands/);
assert.ok(!log.some(([, action]) => action && action !== null && !/^inspect/.test(action)), "no action for an unchanged script");
// a refused pin undoes the whole step
failOn = "character.addWaypoint";
const bad = (await evalTool.execute("c3", { code: code.replace("pin(30", "pin(31") })).content[0].text;
assert.match(bad, /^error line 2 \(ana\): INVALID_ARGUMENT: Pins sit/, bad);
assert.equal(rolled, 1, "rolled back through the turn's mark");
assert.match((await inspectTool.execute("c4", {})).content[0].text, /pin\(30, /, "the scene as script is the one before the failed eval");
failOn = null;
assert.match((await txTool.execute("c5", { action: "undo" })).content[0].text, /no eval of this turn to undo|last eval undone/);
console.log("verify-box-script: ok");
// what a model writes as it would in Python: a thing called stand or floor, a pin at frame 0, a thing among the subjects
const named = runScript(`floor = box(7, 0.02, 6)\nstand = box(0.4, 0.6, 0.4, at=(1, 1))\ndoc = person(stand, at=(2, -3)) | pin(0, (2, -3), face=90) | pin(24)\nc = shot(0, 100, subjects=[doc, stand], size=wide, view=front_three_quarter)`);
assert.equal(named.decls.get("doc").value.posture, "stand", "a posture word stays a posture though a thing has that name");
assert.deepEqual(named.decls.get("doc").value.at, { x: 2, z: -3 });
assert.equal(named.decls.get("doc").value.face, 90, "pin(0, ...) sets the start");
assert.deepEqual(named.decls.get("c").value.subjects, ["doc", "stand"]);
console.log("verify-box-script: natural forms ok");
