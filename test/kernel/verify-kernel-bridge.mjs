#!/usr/bin/env node
// The bridge (src/kernel/scene-kernel.js) and the probe (src/kernel/kernel-probe.js) over the WASM kernel, with an
// in-memory page that keeps its own history as the Studio's stores do:
//  1. the page's own undo and redo are followed by the kernel as its own history steps; a page step that is not
//     the kernel's next step goes in as a patch; where the page has no step, the kernel's history leads
//  2. an owner's delta that arrives while the user holds a gesture does not cost the user's edit
//  3. an owner whose scene is empty is handed the page's scene; an owner that does not answer is taken as gone
//  4. the channel in event frames (kernel-link.js form B), a script here playing the sidecar's side of it
//  5. the journals' room in the browser's storage: other scenes' journals go first, the page's own keys come first
//  6. the probe: what the kernel leaves out is answered by the drawn probe, never told as measured
//  7. the storage's room never cuts the live history short: with no room, and with room for the document but not the
//     whole journal, every edit stays a step of the kernel's history; the storage keeps a journal that starts at the
//     document now, and a reload continues from it
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { loadKernelWasm, kernelResult } from "../../src/kernel/kernel-wasm.js";
import { createSceneKernel, journalRoom, JOURNAL_KEY_PREFIX, JOURNAL_LIMIT, STORAGE_ROOM } from "../../src/kernel/scene-kernel.js";
import { activeScene, sceneDifferences } from "../../src/kernel/kernel-doc.js";
import { installKernelProbe } from "../../src/kernel/kernel-probe.js";
import { kernelLinkEvent, setKernelFollower, LINK_TIMEOUTS } from "../../src/kernel/kernel-link.js";

const kernel = await loadKernelWasm();
const fixture = name => JSON.parse(readFileSync(new URL(`../../native/kernel/fixtures/${name}.cclayproject`, import.meta.url), "utf8"));
const clone = value => JSON.parse(JSON.stringify(value));
const flush = (ms = 15) => new Promise(resolve => setTimeout(resolve, ms));
const ignore = row => !row.path.startsWith("shotDocument.waypoints");
let passed = 0;
const pass = label => { passed++; console.log(`PASS ${label}`); };

/** A storage like the browser's: getItem, setItem, removeItem, key, length; `limit` characters in all (null: none). */
function makeStorage(limit = null) {
	const map = new Map();
	const used = () => [...map].reduce((n, [k, v]) => n + k.length + v.length, 0);
	return {
		map, used,
		get length() { return map.size; }, key: i => [...map.keys()][i] ?? null,
		getItem: key => map.get(key) ?? null,
		setItem(key, value) { const before = map.get(key); map.set(key, String(value)); if (limit !== null && used() > limit) { if (before === undefined) map.delete(key); else map.set(key, before); throw new Error("QuotaExceededError"); } },
		removeItem: key => { map.delete(key); },
	};
}
/** A page whose stores keep their own history: edit() commits, undo() and redo() step it, apply() is the bridge's show. */
function makePage(project, { settle = () => {} } = {}) {
	const page = {
		scene: clone(activeScene(project)), name: project.name, notes: [], past: [], future: [], entries: 0, busy: false, block: null,
		read() { const self = this; return { key: self.scene.id, scene: self.scene, name: self.name, get document() { return { ...project, name: self.name, scenes: { ...project.scenes, activeSceneId: self.scene.id, scenes: [self.scene] } }; } }; },
		commit(next) { const id = `entry-${++this.entries}`; this.past.push({ id, before: this.scene, after: next }); this.future = []; this.scene = next; return id; },
		edit(change) { const next = clone(this.scene); change(next); this.commit(next); settle("commit"); },
		entry(redo = false) { return (redo ? this.future[0] : this.past.at(-1))?.id ?? null; },
		undo() { const e = this.past.pop(); this.future.unshift(e); this.scene = e.before; settle("undo"); },
		redo() { const e = this.future.shift(); this.past.push(e); this.scene = e.after; settle("redo"); },
		apply(next) { return this.commit(clone(next)); },
		composing() { return this.busy; }, notify(message) { this.notes.push(message); }, carry(block) { this.block = block; },
	};
	return page;
}
const kernelScene = bridge => activeScene(bridge.call("doc").document);
const equal = (page, bridge, label) => { assert.deepEqual(sceneDifferences(page.scene, kernelScene(bridge)).filter(ignore), [], label); pass(label); };

// ---- 1. the page's own history and the kernel's ----
{
	const storage = makeStorage();
	let bridge;
	const page = makePage(fixture("01-sit-walk"), { settle: kind => bridge.settled(kind) });
	bridge = createSceneKernel({ page, kernel, storage, session: "b1" });
	await bridge.own();
	assert.equal(bridge.leads(null), true, "no page step: the kernel's history leads");
	page.edit(s => { s.objects[0].x = 1; }); await flush();
	page.edit(s => { s.objects[0].rot = 45; }); await flush();
	page.edit(s => { s.stage.characters[0].x = 0.5; }); await flush();
	assert.equal(bridge.leads(page.entry()), false, "the page has a step of its own: it goes first");
	assert.equal(bridge.list().undo, 3);
	page.undo(); await flush();
	assert.deepEqual([bridge.list().undo, bridge.list().redo], [2, 1], "the kernel took the page's undo as its own undo");
	equal(page, bridge, "the page's undo: the kernel stepped back with it");
	page.undo(); await flush();
	page.redo(); await flush();
	assert.deepEqual([bridge.list().undo, bridge.list().redo], [2, 1]);
	equal(page, bridge, "the page's undo and redo: the kernel's history is the same line");
	// a page step that is not the kernel's next step: the page jumps two entries back in one settle
	const two = page.past.splice(-2); page.future.unshift(...two); page.scene = two[0].before; bridge.settled("undo"); await flush();
	equal(page, bridge, "a page step the kernel's undo does not arrive at goes in as a patch");
	assert.equal(bridge.list().redo, 0, "the patch is a new step of the kernel's history");
	// a reload: the page's history is gone, the kernel's is kept, and it leads
	let again;
	const reloadedPage = makePage({ ...fixture("01-sit-walk") }, { settle: kind => again.settled(kind) });
	reloadedPage.scene = clone(page.scene);
	again = createSceneKernel({ page: reloadedPage, kernel, storage, session: "b1r" });
	await again.own();
	const depth = again.list().undo;
	assert.ok(depth >= 3, `the kept history has ${depth} steps`);
	assert.equal(again.leads(reloadedPage.entry()), true);
	await again.undo();
	assert.equal(again.list().undo, depth - 1);
	assert.equal(again.leads(reloadedPage.entry()), true, "the page's next step is the scene the kernel showed: the kernel leads on");
	await again.undo(); await again.redo();
	equal(reloadedPage, again, "after a reload the kernel's history answers undo, undo, redo");
	reloadedPage.edit(s => { s.objects[0].z = 2; }); await flush();
	assert.equal(again.leads(reloadedPage.entry()), false, "a new edit of the page is the page's step again");
	bridge.close(); again.close();
}

// the owner of parts 2 to 4: another session of the same kernel, asked as a sidecar's session is
const owner = (session, { stale = () => false } = {}) => {
	const ask = (method, params = {}) => kernelResult(kernel.call({ method, session, params }));
	return { ask, link: { session, request: async (method, params) => { await flush(1); if (stale(method)) throw Object.assign(new Error("the kernel session did not answer"), { code: "TIMEOUT" }); return ask(method, params); } } };
};

// ---- 2. a delta that arrives inside the user's gesture ----
{
	const agent = owner("agent-2");
	agent.ask("open", { document: fixture("01-sit-walk") });
	let bridge;
	const page = makePage(fixture("01-sit-walk"), { settle: kind => bridge.settled(kind) });
	bridge = createSceneKernel({ page, kernel, storage: makeStorage(), link: agent.link, session: "b2" });
	const now = agent.ask("doc");
	await bridge.attach({ session: "agent-2", revision: now.revision, document: now.document });
	page.busy = true; // the user drags
	agent.ask("eval", { script: "lamp = box(0.3, 1.6, 0.3, at=(4, 4))" });
	await bridge.receive(agent.ask("delta", { since: now.revision }));
	assert.equal(page.scene.objects.some(o => o.name === "lamp"), false, "nothing is shown inside the gesture");
	const moved = page.scene.objects[0].id;
	page.busy = false; page.edit(s => { s.objects[0].x = 3.25; }); // the drag ends: the user's edit commits
	await flush(40);
	const owned = activeScene(agent.ask("doc").document);
	assert.equal(owned.objects.find(o => o.id === moved).x, 3.25, "the user's edit reached the owner");
	assert.ok(owned.objects.some(o => o.name === "lamp"), "the agent's change stands");
	assert.deepEqual(sceneDifferences(page.scene, owned).filter(ignore), []);
	pass("a delta inside the user's gesture: the page shows the agent's change and the owner holds the user's edit");
	bridge.close();
}

// ---- 3. an empty owner is handed the page's scene; an owner that does not answer is gone ----
{
	let silent = false;
	const agent = owner("agent-3", { stale: () => silent });
	agent.ask("new", { form: "box" });
	let bridge;
	const page = makePage(fixture("03-multi-shot"), { settle: kind => bridge.settled(kind) });
	bridge = createSceneKernel({ page, kernel, storage: makeStorage(), link: agent.link, session: "b3" });
	const start = agent.ask("doc"), mine = clone(page.scene);
	const answer = await bridge.attach({ session: "agent-3", revision: start.revision, document: start.document });
	assert.equal(answer.handedOver, true);
	await flush(40);
	const owned = activeScene(agent.ask("doc").document);
	assert.deepEqual(sceneDifferences(mine, owned).filter(ignore), [], "the owner holds the page's scene");
	assert.deepEqual(sceneDifferences(page.scene, owned).filter(ignore), []);
	pass(`an owner with an empty scene is handed the page's scene (${owned.objects.length} objects, ${owned.stage.characters.length} people, ${owned.shotDocument.shots.length} shots)`);
	assert.equal(bridge.leads(page.entry()), true, "an owner that takes history steps answers undo");
	silent = true;
	page.edit(s => { s.objects[0].x = -2; });
	await flush(60);
	assert.equal(bridge.mode, "owner", "the page owns the document again");
	assert.equal(page.scene.objects[0].x, -2, "the page keeps the edit");
	equal(page, bridge, "an owner that does not answer: the page's kernel owns the document, with the edit");
	bridge.close();
}

// ---- 4. the channel in event frames, this script playing the sidecar's side (bin/agent/box-kernel-session.mjs) ----
{
	const target = new EventTarget();
	globalThis.dispatchEvent = event => target.dispatchEvent(event);
	const SESSION = "box-conversation", ask = (method, params = {}) => kernelResult(kernel.call({ method, session: SESSION, params }));
	const sent = [], heard = [];
	let last = 0, answering = true;
	const send = (name, payload) => { sent.push(name); queueMicrotask(() => kernelLinkEvent(name, clone(payload))); };
	const whole = () => { const { revision, document } = ask("doc"); last = revision; send("kernel.document", { session: SESSION, revision, document }); };
	const tell = () => { const { revision } = ask("revision"); if (revision === last) return; const delta = ask("delta", { since: last }); last = delta.to ?? revision; send("kernel.delta", { session: SESSION, revision: last, delta }); };
	target.addEventListener("cozyclay:command", event => {
		const { type, ...payload } = event.detail;
		heard.push(type);
		if (!answering) return;
		if (type === "kernel.hello") return whole();
		if (type !== "kernel.patch") return;
		try { const { revision } = ask("patch", { ops: payload.ops, ...(Number.isInteger(payload.base) ? { base: payload.base } : {}) }); tell(); send("kernel.patched", { session: SESSION, id: payload.id, revision }); }
		catch (error) { send("kernel.refused", { session: SESSION, id: payload.id, error: { code: error.code, message: error.message } }); whole(); }
	});
	ask("new", { form: "box" });
	ask("eval", { script: "table = box(1.2, 0.74, 0.8, at=(0, 0))\nana = person(stand, at=(2, -2)) | pin(40, (0, 1.2), sit, face=180)\ns1 = shot(0, 120, subjects=[ana], size=wide)" });
	let bridge;
	const page = makePage(fixture("07-empty"), { settle: kind => bridge.settled(kind) });
	bridge = createSceneKernel({ page, kernel, storage: makeStorage(), session: "b4" });
	await bridge.own();
	LINK_TIMEOUTS.event = 80;
	setKernelFollower(bridge, { form: "box", sceneId: page.scene.id }); // the page says hello; the sidecar sends its document
	await flush(30);
	const same = label => { assert.deepEqual(sceneDifferences(page.scene, activeScene(ask("doc").document)).filter(ignore), [], label); pass(label); };
	assert.equal(bridge.mode, "follower"); assert.equal(bridge.following(), SESSION);
	same("event frames: kernel.document makes the page a follower of the session");
	ask("eval", { script: "bench = box(1.4, 0.45, 0.4, at=(0, 1.2))" }); tell(); await flush(30);
	same("event frames: kernel.delta shows the agent's change");
	page.edit(s => { s.objects[0].x = 1.5; }); await flush(30);
	assert.equal(activeScene(ask("doc").document).objects[0].x, 1.5);
	assert.ok(heard.includes("kernel.patch") && sent.includes("kernel.patched"));
	same("event frames: the page's edit goes as kernel.patch and lands");
	// the user's undo is the page's own here, and reaches the owner as a patch
	assert.equal(bridge.leads(page.entry()), false, "this owner takes no history steps: the page's own undo goes first");
	page.undo(); await flush(30);
	assert.equal(activeScene(ask("doc").document).objects[0].x, 0);
	same("event frames: the page's undo reaches the owner as a patch");
	// a patch made on a stale revision: refused, the document follows, the page is put back and the user told
	ask("eval", { script: "crate = box(0.5, 0.5, 0.5, at=(-2, -2))" }); // not told to the page yet
	page.edit(s => { s.objects[0].x = -3; }); await flush(40);
	assert.ok(sent.includes("kernel.refused"));
	assert.match(page.notes.at(-1) ?? "", /revision/, "the user is told the kernel's sentence");
	assert.equal(heard.filter(type => type === "kernel.hello").length, 1, "the document after a refusal is not asked for twice");
	same("event frames: a refused patch puts the page back from kernel.document");
	// the sidecar ends without a word: the next patch is not answered
	answering = false;
	page.edit(s => { s.objects[0].z = 2.5; }); await flush(200);
	assert.equal(bridge.mode, "owner");
	assert.equal(page.scene.objects[0].z, 2.5);
	equal(page, bridge, "event frames: an owner that stops answering is gone after the wait; the page owns the document with the edit");
	setKernelFollower(null); bridge.close();
}

// ---- 5. the journals' room in the browser's storage ----
{
	const storage = makeStorage();
	assert.equal(journalRoom(storage), JOURNAL_LIMIT);
	storage.setItem("cozyclay.scenes.v5", "x".repeat(1_800_000));
	assert.equal(journalRoom(storage), STORAGE_ROOM - 2 * (1_800_000 + "cozyclay.scenes.v5".length), "twice the page's own keys come first");
	storage.setItem("cozyclay.scenes.v5", "x".repeat(2_600_000));
	assert.equal(journalRoom(storage), 0, "a large project keeps no journal");
	pass(`journal room: ${JOURNAL_LIMIT} characters, less when the page's own keys pass ${(STORAGE_ROOM - JOURNAL_LIMIT) / 2}, none past ${STORAGE_ROOM / 2}`);
	// other scenes' journals go, oldest first
	const small = makeStorage();
	small.setItem("cozyclay.scenes.v5", "x".repeat(2_000_000)); // room: about 1,000,000
	small.setItem(`${JOURNAL_KEY_PREFIX}scene-old`, JSON.stringify({ lines: ["y".repeat(700_000)], at: 1 }));
	small.setItem(`${JOURNAL_KEY_PREFIX}scene-new`, JSON.stringify({ lines: ["y".repeat(380_000)], at: 2 }));
	let bridge;
	const page = makePage(fixture("01-sit-walk"), { settle: kind => bridge.settled(kind) });
	bridge = createSceneKernel({ page, kernel, storage: small, session: "b5" });
	await bridge.own();
	page.edit(s => { s.objects[0].x = 1; }); await flush();
	assert.equal(small.getItem(`${JOURNAL_KEY_PREFIX}scene-old`)?.length ?? null, null, "the oldest other journal went");
	assert.ok(small.getItem(`${JOURNAL_KEY_PREFIX}scene-new`), "a newer one that fits stays");
	assert.ok(small.getItem(JOURNAL_KEY_PREFIX + page.scene.id));
	const journals = [...small.map].filter(([name]) => name.startsWith(JOURNAL_KEY_PREFIX)).reduce((n, [name, value]) => n + name.length + value.length, 0);
	assert.ok(journals <= journalRoom(small), `${journals} characters of journals in a room of ${journalRoom(small)}`);
	pass(`journals of other scenes go oldest first: ${journals} characters kept in a room of ${journalRoom(small)}`);
	// the page's own keys leave no room: no journal is kept, the page's save has all of the storage, the edit still lands
	small.setItem("cozyclay.scenes.v5", "x".repeat(2_600_000));
	page.edit(s => { s.objects[0].x = 2; }); await flush();
	assert.equal(small.getItem(JOURNAL_KEY_PREFIX + page.scene.id), null);
	equal(page, bridge, "no room: no journal kept, the edit lands, undo works while the page is open");
	page.undo(); await flush();
	equal(page, bridge, "no room: the page's undo is still followed");
	bridge.close();
}

// ---- 6. the probe answers only for what the kernel read ----
{
	const scene = activeScene(fixture("01-sit-walk")), calls = [];
	const drawn = { restHeight: (...args) => { calls.push(["rest", ...args]); return { y: 0.77, on: "drawn" }; }, boxPersonFacts: input => { calls.push(["facts"]); return new Map([["drawn", [{ characterId: "drawn", frames: [0, 0], kind: "clear", text: "from the drawn probe" }]]]); } };
	let objects = scene.objects;
	const probe = installKernelProbe(kernel, () => ({ objects, characters: scene.stage.characters, frameCount: 360 }), drawn);
	const facts = probe.boxPersonFacts({ characters: scene.stage.characters, objects, frameCount: 360 });
	assert.ok(facts.size > 0 && !facts.has("drawn")); assert.deepEqual(calls, []);
	const seat = objects.find(o => o.recipe.parts.some(p => p.size[1] <= 0.9)) ?? objects[0];
	assert.notEqual(probe.restHeight("sit", seat.x, seat.z, 0, 1).on, "drawn");
	pass("probe: a scene of plain boxes is measured by the kernel");
	// a part that is not a plain box, a routed object, a rig-drawn renderer: the kernel leaves the object out
	const variants = { "a part that is not a plain box": o => ({ ...o, recipe: { ...o.recipe, parts: o.recipe.parts.map(p => ({ ...p, shape: "cylinder" })) } }), "an object on a route": o => ({ ...o, path: { points: [{ x: 0, z: 0 }, { x: 1, z: 1 }] } }), "another renderer": o => ({ ...o, renderer: "asset" }) };
	for (const [label, change] of Object.entries(variants)) {
		objects = scene.objects.map((o, i) => i ? o : change(o));
		calls.length = 0;
		assert.equal(probe.restHeight("sit", 0, 0, 0, 1).on, "drawn", label);
		assert.ok(probe.boxPersonFacts({ characters: scene.stage.characters, objects, frameCount: 360 }).has("drawn"), label);
		assert.deepEqual(calls.map(c => c[0]), ["rest", "facts"], label);
		// hidden, it is in neither measurement: the kernel answers
		objects = scene.objects.map((o, i) => i ? o : { ...change(o), hidden: true });
		assert.notEqual(probe.restHeight("sit", 0, 0, 0, 1).on, "drawn", `${label}, hidden`);
	}
	pass("probe: an object the kernel leaves out (3 kinds) is answered by the drawn probe; hidden, by the kernel");
	// a document the kernel refuses
	objects = scene.objects;
	const refusing = installKernelProbe({ call: () => ({ ok: false, error: { code: "INVALID_DOCUMENT", message: "refused" } }) }, () => ({ objects, characters: [], frameCount: 360 }), drawn);
	assert.equal(refusing.restHeight("sit", 0, 0, 0, 1).on, "drawn");
	assert.ok(refusing.boxPersonFacts({ characters: scene.stage.characters, objects, frameCount: 360 }).has("drawn"));
	pass("probe: a document the kernel refuses is answered by the drawn probe");
	// a rig character's row is not sent to the kernel
	let seen = null;
	const spying = installKernelProbe({ call: request => { seen = request.params.document; return kernel.call(request); } }, () => ({ objects, characters: [], frameCount: 360 }), drawn);
	spying.boxPersonFacts({ characters: [...scene.stage.characters, { id: "rig-1", model: "rig-figure", motionTake: { frames: "x".repeat(1000) } }], objects, frameCount: 360 });
	assert.deepEqual(activeScene(seen).stage.characters.map(c => c.model), scene.stage.characters.map(() => "proxy-figure"));
	pass("probe: only box persons are sent to be measured");
	delete globalThis.__cozyclayBoxPerson;
}
// ---- 7. the live history and the storage's room ----
{
	const roomOf = room => { const storage = makeStorage(); storage.setItem("cozyclay.scenes.v5", "x".repeat(Math.ceil((STORAGE_ROOM - room) / 2) - "cozyclay.scenes.v5".length)); return storage; };
	// no room at all (a project whose own save takes half the storage): nothing is kept, the history lives on
	{
		const storage = roomOf(0);
		assert.equal(journalRoom(storage), 0);
		let bridge;
		const page = makePage(fixture("01-sit-walk"), { settle: kind => bridge.settled(kind) });
		bridge = createSceneKernel({ page, kernel, storage, session: "b7a" });
		await bridge.own();
		for (let i = 1; i <= 4; i++) { page.edit(s => { s.objects[0].x = i; }); await flush(); }
		assert.equal(bridge.list().undo, 4, "no room: four edits are four steps of the kernel's history");
		assert.equal(bridge.journalKept(), "none");
		assert.equal(storage.getItem(JOURNAL_KEY_PREFIX + page.scene.id), null);
		page.undo(); await flush();
		assert.deepEqual([bridge.list().undo, bridge.list().redo], [3, 1], "no room: the page's undo is the kernel's own undo");
		page.redo(); await flush();
		assert.deepEqual([bridge.list().undo, bridge.list().redo], [4, 0], "no room: the page's redo is the kernel's own redo");
		equal(page, bridge, "no room: four edits, undo and redo are steps of one history while the page is open");
		// the page has no step left: the kernel's history answers
		page.past = []; page.future = [];
		assert.equal(bridge.leads(page.entry()), true);
		assert.equal((await bridge.undo()).status, "undone");
		assert.equal(activeScene(bridge.document()).objects[0].x, 3, "the kernel's own undo steps back one edit");
		// a patch the kernel's check refuses (a pin two frames after the last), with the journal let go: the kernel
		// takes the page's document whole and its history starts again there
		page.edit(s => { const c = s.stage.characters[0]; c.layer.waypoints.push({ ...c.layer.waypoints.at(-1), id: "waypoint-page-7", frame: 118 }); }); await flush();
		assert.equal(bridge.adopted().length, 1);
		equal(page, bridge, "no room: a refused patch is taken whole");
		bridge.close();
	}
	// room for the document, not for the whole journal: the storage keeps a journal that starts at the document now
	{
		const size = JSON.stringify(fixture("01-sit-walk")).length;
		const storage = roomOf(Math.round(size * 2.5));
		let bridge;
		const page = makePage(fixture("01-sit-walk"), { settle: kind => bridge.settled(kind) });
		bridge = createSceneKernel({ page, kernel, storage, session: "b7b" });
		await bridge.own();
		assert.equal(bridge.journalKept(), "whole");
		let edits = 0;
		while (bridge.journalKept() === "whole" && edits < 200) { edits++; page.edit(s => { s.objects[0].recipe.parts[0].size[0] = 0.1 + edits / 100; s.objects[0].name = "edited ".repeat(40) + edits; }); await flush(); }
		assert.equal(bridge.journalKept(), "now", `after ${edits} edits the whole journal passed the room`);
		for (let i = 0; i < 3; i++) { edits++; page.edit(s => { s.objects[0].x = edits; }); await flush(); }
		assert.equal(bridge.list().undo, edits, `${edits} edits, ${edits} steps: the live history did not start again`);
		const stored = storage.getItem(JOURNAL_KEY_PREFIX + page.scene.id);
		assert.ok(stored && stored.length <= journalRoom(storage), "the kept journal fits the room");
		pass(`room for the document only: ${edits} edits stay ${edits} steps; the storage keeps ${stored.length} characters in a room of ${journalRoom(storage)}`);
		page.undo(); await flush();
		equal(page, bridge, "room for the document only: the page's undo is followed");
		page.redo(); await flush();
		// a reload continues from the document as it was when the journal was last kept
		let again;
		const reloaded = makePage(fixture("01-sit-walk"), { settle: kind => again.settled(kind) });
		reloaded.scene = clone(page.scene);
		again = createSceneKernel({ page: reloaded, kernel, storage, session: "b7c" });
		await again.own();
		equal(reloaded, again, "a reload opens the kept journal on the same document");
		assert.equal(again.list().undo, 0, "the kept journal starts at the document: no steps back past it");
		bridge.close(); again.close();
	}
}
console.log(`${passed} checks passed`);
