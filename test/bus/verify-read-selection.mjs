// What the Studio model reads in parts: the selection of inspect_studio (studio-read-filter.js, studio-inspect-read.js),
// what changed since a revision (studio-change-log.js), the turn context as changes (studio-context-delta.mjs) and the
// receipt as its sender reads it (receipt-view.mjs). Pure modules, generated rows.
import assert from "node:assert/strict";
import { selectRows, pickFields, unknownFields, pageRows } from "../../src/studio-read-filter.js";
import { entitiesPage, documentArgs, documentFields } from "../../src/studio-inspect-read.js";
import { createChangeLog } from "../../src/studio-change-log.js";
import { createContextShown, liveContexts, newestContextPart, STUDIO_CONTEXT_PART } from "../../bin/agent/studio-context-delta.mjs";
import { receiptForModel } from "../../bin/agent/receipt-view.mjs";

const check = (name, run) => { run(); console.log(`PASS ${name}`); };
const box = (x, z, half = 0.5) => ({ min: { x: x - half, y: 0, z: z - half }, max: { x: x + half, y: 1, z: z + half } });
const row = (id, x, z, extra = {}) => ({ id, kind: "object", name: `Thing ${id}`, renderer: "cube", position: { x, y: 0, z }, bounds: box(x, z), parentId: null, ...extra });
const rows = [row("a", 0, 0), row("b", 2, 0), row("c", 10, 0, { renderer: "light", bounds: null }), row("g", 5, 5, { renderer: "empty" }), row("g1", 5, 5, { parentId: "g" }), row("g2", 6, 5, { parentId: "g1" }),
	{ id: "actor", kind: "character", name: "Mina", position: { x: 1, y: 0, z: 0 } }];
const ids = found => found.rows.map(r => r.id);

check("a selection narrows by group, region, distance, kind or renderer, and says what it cannot answer", () => {
	assert.deepEqual(ids(selectRows(rows, { under: "g" })), ["g1", "g2"], "a group's parts at every depth");
	assert.deepEqual(ids(selectRows(rows, { box: { min: { x: -1, y: 0, z: -1 }, max: { x: 1.2, y: 1, z: 1 } } })), ["a", "actor"], "a box takes what overlaps it; a row without a box is its point");
	const near = selectRows(rows, { near: { id: "a", radiusM: 1.6 } });
	assert.deepEqual(near.rows.map(r => [r.id, r.distanceM]), [["actor", 0.5], ["b", 1]], "nearest first, by the gap between boxes, without the thing itself");
	assert.deepEqual(ids(selectRows(rows, { select: ["light", "character"] })), ["actor", "c"]);
	assert.deepEqual(selectRows(rows, { near: { id: "ghost", radiusM: 3 } }), { rows: [], told: { near: "no entity ghost" } });
	assert.deepEqual(selectRows(rows, { inView: true }, { inView: null }).told, { inView: "no camera to look through" });
	assert.deepEqual(pickFields(near.rows[0], ["name"]), { id: "actor", name: "Mina", distanceM: 0.5 });
	assert.deepEqual(unknownFields(rows, ["name", "nope"]), ["nope"]);
});

check("a page stops at its character bound with a cursor that continues exactly", () => {
	const many = Array.from({ length: 50 }, (_, i) => row(`r${String(i).padStart(2, "0")}`, i, 0, { name: "n".repeat(300) }));
	const first = pageRows(many, 0, 400, r => r, 5000);
	assert.ok(first.cutByChars && first.page.length > 1 && first.page.length < 50);
	const page = entitiesPage({ rows: many, args: { fields: ["name"] }, offset: first.page.length, limit: 400, map: r => r, cursorAt: at => `at ${at}`, facts: {}, log: createChangeLog() });
	assert.equal(page.entities[0].id, many[first.page.length].id); assert.equal(page.total, 50); assert.equal(page.nextCursor, null);
	// an empty page says nothing about its fields; a field no row of the scene carries is named
	const none = entitiesPage({ rows: many, args: { query: "zz", fields: ["name", "nope"] }, offset: 0, limit: 12, map: r => r, cursorAt: () => "", facts: {}, log: createChangeLog() });
	assert.deepEqual([none.entities, none.unknownFields], [[], ["nope"]]);
});

check("since lists what changed after a revision: a stored row, a row that derives from it, a change with no new revision, a removal", () => {
	const log = createChangeLog(), facts = revision => ({ changedAt: id => log.changedAt(id), countedFrom: log.countedFrom, revision });
	const stored = [{ id: "g" }, { id: "g1", x: 5 }], read = [{ id: "g", bounds: box(5, 5) }, { id: "g1", bounds: box(5, 5) }];
	log.note("objects", stored, 3); log.see(read, 3);
	assert.deepEqual(ids(selectRows(read, { since: 3 }, facts(3))), []);
	// the part moves at revision 4: its group's row (the box of its parts) changes with it
	log.note("objects", [stored[0], { id: "g1", x: 7 }], 4); log.see([{ id: "g", bounds: box(7, 5) }, { id: "g1", bounds: box(7, 5) }], 4);
	assert.deepEqual(ids(selectRows(read, { since: 3 }, facts(4))), ["g", "g1"]);
	assert.deepEqual(ids(selectRows(read, { since: 4 }, facts(4))), []);
	// a row that changes with no new revision (the binding stamps it half past): a read at revision 4 came before it
	log.see([{ id: "g", bounds: box(7, 5) }, { id: "g1", bounds: box(7, 5), rigReady: true }], 4.5);
	assert.deepEqual(ids(selectRows(read, { since: 4 }, facts(4))), ["g1"]);
	log.note("objects", [stored[0]], 6); log.note("stage", undefined, 6);
	assert.deepEqual([log.removedSince(4), log.removedSince(6), log.partsSince(5)], [["g1"], [], ["stage"]]);
	// a revision the count does not reach, one ahead of the scene's, another scene opened at the same revision: every row, and why
	assert.match(selectRows(read, { since: 1 }, facts(6)).told.since, /counted from revision 3; every row is listed/);
	const ahead = selectRows(read, { since: 40 }, facts(6));
	assert.equal(ahead.rows.length, 2); assert.match(ahead.told.since, /revision 40 is ahead of this scene's \(6\)/);
	log.reset(true); log.note("objects", stored, 6);
	const opened = selectRows(read, { since: 6 }, facts(6));
	assert.equal(opened.rows.length, 2); assert.match(opened.told.since, /this scene was opened at revision 6; every row is listed/);
});

check("a document read narrows by name, by a renderer and a kind together, and keeps a kind without rows when nothing narrows", () => {
	const shots = [{ id: "shot-1", name: "Wide" }], facts = {};
	assert.deepEqual(documentArgs({ rows, shots, args: { scope: "document", select: ["shot"] }, facts }).args, { scope: "document", select: ["shot"] }, "as before");
	assert.deepEqual(documentArgs({ rows, shots, args: { query: "Mina" }, facts }).args.ids, ["actor"]);
	const mixed = documentArgs({ rows, shots, args: { select: ["light", "shot", "stage"] }, facts }).args;
	assert.deepEqual([mixed.select, mixed.ids], [["shot", "stage", "object"], ["c", "shot-1", "shot", "stage"]]);
	assert.deepEqual(documentArgs({ rows, shots, args: { select: ["light", "stage"], under: "g" }, facts }).args.ids, [], "a region or a group narrows to rows");
	const read = documentFields({ document: { objects: [] }, schema: { objects: {} } }, { fields: ["name"] }, {}, createChangeLog());
	assert.deepEqual(read, { document: { objects: [] } }, "no set schema with fields, and an empty read names no unknown field");
});

const context = (revision, entities, index, extra = {}) => ({ host: { workspaceId: "w", documentEpoch: "d", sceneId: "s", sceneEpoch: "e" }, revision: { scene: revision }, actionIndex: [{ id: "a.b" }],
	entities, entityPage: { total: index.length }, entityIndex: index, ...extra });
const detail = (id, x) => ({ id, kind: "object", name: id, position: { x, y: 0, z: 0 }, scale: { x: 1, y: 1, z: 1 } }), mark = (id, x) => ({ id, kind: "object", name: id, position: { x, y: 0, z: 0 } });
const pad = Array.from({ length: 30 }, (_, i) => mark(`pad-${i}`, i));
const changesOf = part => JSON.parse(STUDIO_CONTEXT_PART.exec(part)[2]);

check("a later turn's context is the changes since the one shown; what cannot be told as changes is sent whole", () => {
	const shown = createContextShown();
	const one = shown.compose(JSON.stringify(context(5, [detail("a", 0), detail("b", 1)], [mark("a", 0), mark("b", 1), mark("c", 2), ...pad])));
	assert.ok(one.startsWith("<studio-context>\n"));
	// b moves and is now only indexed, c is gone, d is new
	const two = shown.compose(JSON.stringify(context(7, [detail("a", 0), detail("d", 9)], [mark("a", 0), mark("b", 4), mark("d", 9), ...pad])), one);
	assert.ok(two.startsWith('<studio-context changes since="5">\n'));
	const told = changesOf(two);
	assert.deepEqual(told.entityIndex, [mark("b", 4), mark("d", 9)]); assert.deepEqual(told.removedIds, ["c"]); assert.deepEqual(told.revision, { scene: 7 });
	assert.deepEqual(told.entities, [detail("d", 9), { id: "b", kind: "object", detailsOmitted: true }], "a row no longer given in detail is said: its earlier detail does not stand");
	assert.equal(shown.wholeOf(two).startsWith("<studio-context>\n"), true);
	const next = revision => JSON.stringify(context(revision, [detail("a", 0), detail("d", 9)], [mark("a", 0), mark("b", 4), mark("d", 9), ...pad]));
	// the conversation does not end with the part sent last (a turn that never reached it, a conversation cut back): whole
	assert.ok(shown.compose(next(8), one).startsWith("<studio-context>\n"));
	const four = shown.compose(next(9), shown.compose(next(8)));
	assert.ok(four.startsWith('<studio-context changes since="8">'));
	// a note after the JSON that this turn no longer carries would stand in the earlier part: whole
	const noted = shown.compose(`${next(10)}\nA motion runs.`, four);
	assert.ok(noted.startsWith("<studio-context changes") && noted.includes("\nA motion runs.\n</studio-context>"));
	assert.ok(shown.compose(next(11), noted).startsWith("<studio-context>\n"));
	// another action list (the diet keeps it in the system prompt), another scene, an index that does not name every entity
	const base = shown.compose(next(12));
	assert.ok(shown.compose(JSON.stringify({ ...JSON.parse(next(13)), actionIndex: [] }), base).startsWith("<studio-context>\n"));
	const again = shown.compose(next(14));
	assert.ok(shown.compose(JSON.stringify({ ...JSON.parse(next(15)), entityPage: { total: 500, indexOmitted: 100 } }), again).startsWith("<studio-context>\n"));
});

check("the live contexts of a view are the newest whole one and the changes after it", () => {
	const prompt = text => ({ role: "user", content: [{ type: "text", text }, { type: "text", text: "words" }] });
	const isPart = part => /^<studio-context(?:>| changes since=)/.test(part.text ?? "");
	const messages = [prompt("<studio-context>\n{}\n</studio-context>"), prompt('<studio-context changes since="1">\n{}\n</studio-context>'), { role: "user", content: [{ type: "text", text: "a steer" }] },
		prompt("<studio-context>\n{}\n</studio-context>"), { role: "assistant", content: [] }, prompt('<studio-context changes since="3">\n{}\n</studio-context>')];
	assert.deepEqual([...liveContexts(messages, isPart)].sort(), [3, 5], "the chain before the newest whole context is superseded");
	assert.equal(newestContextPart(messages), '<studio-context changes since="3">\n{}\n</studio-context>');
	assert.equal(newestContextPart([{ role: "user", content: "plain" }]), null);
});

check("a receipt leaves out of delta only what equals what the call sent, and only where that is shorter", () => {
	const patched = (name, position, scale) => [{ path: "object.renderer", text: "cube" }, { path: "object.position", vec: position }, { path: "object.scale", vec: scale }, { path: "object.name", text: name }];
	const receipt = { ok: true, commandId: "c", receiptId: "r", host: { sceneId: "s" }, status: "completed", revision: { before: 1, after: 2 }, affectedIds: ["cube", "cube-2"],
		delta: [{ id: "cube", after: { bounds: box(0, 0), patched: patched("Slab", { x: 8, y: 0.003, z: 20 }, { x: 4, y: 0.2, z: 2 }) } }, { id: "cube-2", after: { bounds: box(3, 0), patched: patched("Post 2", { x: 3, y: 0, z: 0 }, { x: 1, y: 1, z: 1 }) } }],
		checks: { coverage: "tag", overlapIds: [] }, undo: { historyEntryId: "h", entries: 1, canUndoDirect: false }, warnings: [] };
	const ops = [{ op: "create", source: { kind: "cube" }, name: "Slab", position: { world: { x: 8, y: 0, z: 20 } }, scale: { x: 4, y: 0.2, z: 2 } }, { op: "create", source: { kind: "cube" }, name: "Post", position: { world: { x: 3, y: 0, z: 0 } } }];
	const view = receiptForModel(receipt, { ops });
	assert.deepEqual(Object.keys(view), ["ok", "receiptId", "status", "revision", "affectedIds", "delta", "warnings", "undo", "checks", "asAsked"]);
	assert.deepEqual(view.delta[0].after.patched.map(p => p.path), ["object.renderer", "object.position"], "the lifted position stays, the name and the scale as sent leave");
	assert.equal(view.delta[1].after.patched.length, 4, "a renamed object matches no op: its row stays whole");
	assert.match(view.asAsked, /^2 landed fields equal to what this call sent/);
	assert.deepEqual([view.undo, view.checks], [{ canUndoDirect: false }, { overlapIds: [] }]);
	// one short field: leaving it out and saying so would be longer
	const short = receiptForModel({ ...receipt, delta: [receipt.delta[1]] }, { ops: [{ op: "update", id: "cube-2", name: "Post 2" }] });
	assert.equal(short.asAsked, undefined); assert.equal(short.delta[0].after.patched.length, 4);
	// a receipt that opens another scene keeps the host that names it; a refusal passes as it is
	assert.deepEqual(receiptForModel({ ...receipt, nextHost: { sceneId: "t" }, host: { sceneId: "t" } }, { ops }).host, { sceneId: "t" });
	const refusal = { ok: false, code: "STALE_SCENE", host: { sceneId: "s" } };
	assert.equal(receiptForModel(refusal, { ops }), refusal);
});

check("one cut keeps each frame's exact measurements once and the original review intact", () => {
	const sampledChecks = Array.from({ length: 6 }, (_, i) => ({
		frame: i * 17, shot: "cut", screenFraction: (i + 1) / 7, clipped: i === 3, occluded: i > 3, behindCamera: i === 5,
	}));
	const issueFrames = [{ frame: 51, codes: ["CLIPPED"] }];
	const receipt = { ok: true, receiptId: "frame", delta: [], look: { status: "attached", checks: { framing: { sampledChecks, issueFrames } } } };
	const before = JSON.stringify(receipt);
	const view = () => receiptForModel(receipt, {}).look.checks.framing;
	const lean = view();
	assert.equal(JSON.stringify(receipt), before);
	assert.equal(lean.issueFrames, issueFrames);
	const { shot, screenFractionByFrame, clippedFrames, occludedFrames, behindCameraFrames } = lean.sampledChecks;
	assert.deepEqual(sampledChecks.map(({ frame }) => ({ frame, shot, screenFraction: screenFractionByFrame[frame],
		clipped: clippedFrames.includes(frame), occluded: occludedFrames.includes(frame), behindCamera: behindCameraFrames.includes(frame) })), sampledChecks);
	assert.ok(JSON.stringify(lean.sampledChecks).length < JSON.stringify(sampledChecks).length / 2);
	for (const change of [{ shot: "other" }, { frame: 0 }, { unknown: true }, { clipped: null }]) {
		const last = sampledChecks[5];
		sampledChecks[5] = { ...last, ...change };
		assert.equal(view().sampledChecks, sampledChecks);
		sampledChecks[5] = last;
	}
});
console.log("verify-read-selection: all checks passed");
