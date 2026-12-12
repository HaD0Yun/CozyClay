// The draft of a motion written while the Studio agent works (motion-door.mjs background). When the motion writer's
// first compile goes through, each prop of it that the scene the writer read lacks enters the Studio scene as the
// stand-in the install makes (install.js addStandIn), and the boxes and the floor of that compile become the ones an edit
// is measured against (motion-fit.mjs), so the agent can give the stand-ins their look while the writer rewrites. The
// writer is told nothing of it. At the install (plan), a stand-in is untouched when its Studio record is still the one
// the draft read after making it: an untouched one is set to the final prop's place, turn and size (a new stand-in when
// the final box needs another kind of object), one changed meanwhile to the final place and turn only. A draft prop
// the final motion no longer has is removed when untouched and kept otherwise. A motion that fails or is stopped removes
// its untouched stand-ins and says what it removed and what it left (failed). Only geometry, ids and records.
// A writer's first scene comes before its first compile (onScene, as soon as the call's scene has streamed whole): its
// props the Studio lacks are made as stand-ins then, ahead of the draft, and the agent is not told. The first compile
// that goes through takes each as its own when it is still the box of that compile at its place; another one, not
// changed meanwhile, is removed and made again from the compile, so the draft the agent is answered is the compile's.
// A scene the writer placed before any spec (the motion tool's placed answer, cc-told pi/placed.rs) makes the draft too, from that scene with its bodies standing;
// a later compile updates the draft (follow). Each compile's facts (motion-facts.mjs) go to onFacts.
//   draftOf(options)  -> { onScene, onCompiled, plan(props, standInOf), failed(error) }
import { boxesOf, contactLines, floorCells, rememberBoxes, sideLines, usedText } from "./motion-fit.mjs";
import { travelsOf } from "./motion-sides.mjs";
import { standInLines } from "./motion-props.mjs";
import { factsOf } from "./motion-facts.mjs";
import { boxKey, changesOf } from "./draft-update.mjs";

const HEAD = "A draft: the motion writer's first compiled scene. The motion is still being rewritten and is not installed.";
const PLACED = "A draft: the motion writer's scene, placed before any motion of it is compiled. Until an update (update: true) used is the boxes and where the bodies stand, and there are no contacts; the first compile answers an update with its used and contacts, and so does a later one that moves, adds or drops a prop.";
const NOTE = " standIns are the objects added now for the props of this compile that the scene lacked, each the stand-in the install makes; used names the boxes and the floor of this compile, and an edit of one of these objects answers motionFit against its box here. At the install a stand-in is set to the final motion's place and turn, and one not changed since the draft to its size too (replaced by a new stand-in when the final box needs another kind of object); one tilted or attached to a body stays as it is beside a new stand-in; one whose prop the final motion no longer has is removed when not changed and kept otherwise. The result's propsSet says what the install changed since the draft. motion_result answers again once the motion is installed.";
/** The props of a writer's scene as the clip props of frame 0 a stand-in is made from (install.js standInOf): each box
 *  or ball with its size and centre; a line, or a prop without a size or a place, has none. */
const sceneProps = scene => (Array.isArray(scene?.props) ? scene.props : []).filter(p => typeof p?.id === "string" && !p.line && Array.isArray(p.size) && (p.size.length === 3 || (p.shape === "sphere" && p.size.length >= 1)) && p.size.every(v => Number.isFinite(v) && v > 0) && Array.isArray(p.at) && p.at.length === 3 && p.at.every(Number.isFinite))
	.map(p => { const half = finite(p.turn) * Math.PI / 360; return { id: p.id, size: [...p.size], ...(p.shape === "sphere" ? { shape: "sphere" } : {}), pos: [...p.at], quat: [0, Math.sin(half), 0, Math.cos(half)] }; });
const MOST = 12; // the lines of an update's changed; what is past them is counted (the install's propsSet says each)
const failure = (code, message) => Object.assign(new Error(message), { code });
const byId = rows => new Map((Array.isArray(rows) ? rows : []).map(row => [row?.id, row]));
const finite = v => (Number.isFinite(v) ? v : 0);
// a clip keeps places to 0.00001 m (clip.js) and a stand-in's turn to 0.01 degrees (install.js): the same box within these
const near = (a, b, by = 1e-4) => Math.abs(a - b) <= by;
// a Studio record with its keys in one order; its flat tops are measured, not held
const recordOf = row => (row ? JSON.stringify(Object.keys(row).filter(k => k !== "tops").sort().map(k => [k, row[k]])) : null);
const named = ids => ids.join(", ");

/**
 * draftOf({ hold, onDraft, key, known, run, describe, readClip, addStandIn, standInOf }). hold(steps): runs editor steps
 * holding the scene under their own mark, undone when one throws (motion-door.mjs), or null: no draft is made (a call
 * that waits, the direct key). onDraft(answer, watch): once with the draft's answer; with null when stand-ins were made
 * ahead of it (watch() reads the scene for stand-ins gone meanwhile). onFacts({ n, facts }): each compile's facts;
 * characters: studioScene ids.characters, which name the bodies in them. key: the conversation the boxes are kept
 * under; known: studioScene ids.props (the props of the scene the writer read); boxed(placed): placed without the props that
 * are no boxes (motion-run.mjs: the objects with no box of their own); run(action, args): an editor step (null
 * when refused); describe(): the Studio's describe answer.
 * onCompiled({ n, scene, spec, clip }): the writer's harness after each compile that went through (pi/harness.mjs); the
 * draft's answer names where the clip's bodies meet the objects (contacts: motion-fit.mjs contactLines).
 * plan(props): inside the install, the clip's props -> null (no draft) or { drafted: { <prop>: { id, untouched, size } }
 * (install.js drafted), remove: [{ prop, id, replaced? }] (untouched stand-ins to remove after the install), kept:
 * [{ prop, id }], lost: { <prop>: { id, why } } (a draft stand-in that cannot carry the final prop), replaced:
 * { <prop>: id }, touched: [ids changed meanwhile], at: Map(id -> describe row before the install) }.
 * failed(error): a motion that ends without an install: removes the untouched stand-ins and adds to the error's message
 * what it removed and what it left; -> the error.
 */
export function draftOf({ hold = null, onDraft = () => {}, onFacts = () => {}, key, known = {}, characters = {}, boxed = placed => placed, run, describe, readClip, addStandIn, standInOf }) {
	let job = null; // the draft: Promise of { made: { <prop>: { id, kind, size } }, records: Map(id -> record), undo } or null
	// the scene read before and after each call of the agent (motion-door.mjs), at the install and at a failure: the
	// Studio gives a removed id to the next object of its kind, so an id seen missing is the draft's again only under a
	// record it had as the draft's (a removal undone); under another record it is another object (gone)
	const gone = new Set(), records = new Map(); // id -> the records the draft's stand-in had
	const see = (draft, rows) => {
		for (const { id } of Object.values(draft.made)) {
			const row = rows.get(id), record = recordOf(row), had = records.get(id) ?? records.set(id, new Set([draft.records.get(id)])).get(id);
			if (!row) gone.add(id);
			else if (had.has(record)) gone.delete(id);
			else if (!gone.has(id)) had.add(record);
		}
	};
	let ahead = null; // the stand-ins made from the writer's first scene, before the draft: Promise of { made, records, undo } or null
	let shown = null; // the stand-ins the Studio holds now (ahead's, then the draft's): the watch never waits on the scene's holder
	const watch = async () => { if (shown) see(shown, byId((await describe())?.objects)); };
	// answer: the draft's, or none (stand-ins made ahead, or a draft whose steps the Studio refused): only the watch is handed over
	const watching = draft => {
		shown = Object.keys(draft.made).length ? draft : null;
		try { onDraft(draft.answer ?? null, shown ? watch : null); } catch { /* a failing view never fails the run */ }
		return draft;
	};
	// the stand-ins of the props the scene lacks and the draft has none of yet; their records as the Studio holds them
	const add = async (props, made, kept) => {
		const fresh = [];
		for (const prop of props) {
			if (known[prop.id] || made[prop.id]) continue;
			const id = await addStandIn(prop, run);
			if (!id) throw failure("studio", "The Studio refused a stand-in of the draft.");
			const { kind, size, placement } = standInOf(prop);
			made[prop.id] = { id, kind, size, placement };
			fresh.push(id);
		}
		const rows = Object.keys(made).length ? byId((await describe())?.objects) : new Map();
		for (const id of fresh) kept.set(id, recordOf(rows.get(id)));
		const placed = Object.fromEntries([...Object.entries(known).map(([prop, entry]) => [prop, entry.id]), ...Object.entries(made).map(([prop, entry]) => [prop, entry.id])]);
		return { rows, placed: boxed(placed) };
	};
	// a stand-in made ahead is the compile's when the compile has its prop as the same kind of object, of the same size, at
	// the same place and turn (within what a clip keeps: 0.0001 m, 0.02 degrees); another one whose record is still the one read after making it is removed (add then makes
	// the compile's), and one changed meanwhile stays as the draft's stand-in of that prop (plan deals with it)
	const settle = async (made, kept, props) => {
		const rows = byId((await describe())?.objects), now = new Map(props.map(prop => [prop.id, prop])), stale = [];
		for (const [prop, entry] of Object.entries(made)) {
			const next = now.has(prop) ? standInOf(now.get(prop)) : null, row = rows.get(entry.id);
			if (next && next.kind === entry.kind && next.size.every((v, k) => near(v, entry.size[k])) && ["x", "y", "z"].every(k => near(next.placement[k], entry.placement[k])) && near(next.placement.rot, entry.placement.rot, 0.02)) continue;
			if (!row || recordOf(row) !== kept.get(entry.id)) continue;
			stale.push(entry.id); delete made[prop]; kept.delete(entry.id); records.delete(entry.id); gone.delete(entry.id);
		}
		if (stale.length && !await run("object.remove", { ids: stale })) throw failure("studio", "The Studio refused to remove a stand-in of the draft.");
	};
	// the first scene of the writer that has a prop the Studio lacks, as soon as it has streamed whole (pi/harness.mjs
	// onSceneSent): its stand-ins are made while the rest of that call streams and compiles
	const onScene = ({ scene }) => {
		const props = sceneProps(scene);
		if (!hold || job || ahead || !props.some(prop => !known[prop.id])) return;
		ahead = hold(async () => { const made = {}, kept = new Map(); await add(props, made, kept); return { made, records: kept, undo: () => {} }; }).then(watching, () => null);
	};
	// an update of the draft: the boxes, the floor and the contacts an edit is measured against are now this compile's,
	// and the agent is told (onDraft with update: true) what differs from the props the draft's stand-ins were made from
	// (changed: against those, so an update the agent did not read loses nothing); no stand-in is made, moved or removed
	// (the install does that: plan, propsSet). Answered when those lines differ from the last ones told, and at the
	// first compile of a scene that was placed before (its used and contacts are the first the agent gets).
	const follow = async (draft, n, scene, spec, clip, first) => {
		const { placed } = await add([], draft.made, draft.records);
		draft.undo();
		const undo = rememberBoxes(key, scene, placed, floorCells(clip), { clip, spec }), contacts = contactLines(key), sides = sideLines(key), changed = changesOf(draft.props, clip.props, draft.made, id => Boolean(known[id]));
		const lines = changed.length > MOST ? [...changed.slice(0, MOST), `and ${changed.length - MOST} more props differ (the result's propsSet says each at the install)`] : changed.length || !draft.changed?.length ? changed : ["no prop differs from the draft's stand-ins any more"];
		const next = { ...draft, undo, changed, answer: { ok: true, draft: true, update: true, installed: false, compile: n, changed: lines, used: usedText(boxesOf(key), travelsOf(clip)), ...(contacts.length ? { contacts } : {}), ...(sides.length ? { sides } : {}) } };
		return first || JSON.stringify(changed) !== JSON.stringify(draft.changed ?? []) ? watching(next) : next;
	};
	let boxes = null, standing = false; // of the compile the draft follows now: its props (boxKey), whether it was a placed scene
	const onCompiled = ({ n, scene, spec, clip: file, told: lines = [], placed: still = false }) => {
		if (!hold) return;
		let clip, kept;
		try { clip = readClip(file); kept = structuredClone(spec ?? null); } catch { return; } // the next compile that goes through is the draft then
		if (!still) try { onFacts({ n, facts: factsOf({ clip, spec: kept, told: lines, ids: characters }) }); } catch { /* a failing view never fails the run */ }
		const now = boxKey(clip.props), first = standing && !still;
		if (job) {
			// held now, in the order of the compiles and before the install (which waits for the draft while it holds the scene)
			if (now === boxes && !first) return;
			boxes = now; standing = standing && still;
			const was = job;
			job = hold(async () => { const draft = await was; return draft?.answer ? follow(draft, n, scene, kept, clip, first) : draft; }).catch(() => was);
			return;
		}
		boxes = now; standing = still;
		// the steps made ahead held the scene before these (one holder, in order), so they have ended when these run
		job = hold(async () => {
			const early = ahead && await ahead, made = { ...early?.made }, records = new Map(early?.records);
			if (early) await settle(made, records, clip.props ?? []);
			const { rows, placed } = await add(clip.props ?? [], made, records);
			const undo = rememberBoxes(key, scene, placed, floorCells(clip), { clip, spec: kept }), contacts = contactLines(key), sides = sideLines(key);
			return { made, records, undo, props: clip.props ?? [], answer: { ok: true, draft: true, installed: false, compile: n, standIns: standInLines(made, rows), used: usedText(boxesOf(key), travelsOf(clip)), ...(contacts.length ? { contacts } : {}), ...(sides.length ? { sides } : {}), note: `${still ? PLACED : HEAD}${NOTE}` } };
		// steps the Studio refused (undone), or that no turn held: what was made ahead stays the motion's, and no draft is answered
		}).then(watching, async () => (ahead && await ahead) ?? null);
	};
	const plan = async props => {
		const draft = await (job ?? ahead);
		if (!draft || (!props.length && !Object.keys(draft.made).length)) return null;
		const at = byId((await describe())?.objects), final = new Map(props.map(prop => [prop.id, prop]));
		see(draft, at);
		const out = { drafted: {}, remove: [], kept: [], lost: {}, replaced: {}, touched: [], at };
		for (const [prop, entry] of Object.entries(draft.made)) {
			const row = gone.has(entry.id) ? null : at.get(entry.id), untouched = Boolean(row) && recordOf(row) === draft.records.get(entry.id), next = final.get(prop);
			if (row && !untouched) out.touched.push(entry.id);
			if (!next) { if (untouched) out.remove.push({ prop, id: entry.id }); else if (row) out.kept.push({ prop, id: entry.id }); continue; }
			const why = !row ? "gone" : finite(row.rotX) || finite(row.rotZ) ? "tilted" : row.attach ? "attached to a body" : null;
			if (why) out.lost[prop] = { id: entry.id, why };
			else if (untouched && standInOf(next).kind !== entry.kind) { out.replaced[prop] = entry.id; out.remove.push({ prop, id: entry.id, replaced: true }); }
			else out.drafted[prop] = { id: entry.id, untouched, size: entry.size, place: { x: finite(row.x), y: finite(row.y), z: finite(row.z), rot: finite(row.rot) } };
		}
		return out;
	};
	const failed = async error => {
		const draft = await (job ?? ahead);
		if (!draft) return error;
		draft.undo();
		const all = Object.values(draft.made).map(entry => entry.id);
		if (!all.length) return error;
		let ids = all.filter(id => !gone.has(id)), text;
		try {
			text = await hold(async () => {
				const at = byId((await describe())?.objects);
				see(draft, at);
				ids = all.filter(id => !gone.has(id));
				const here = ids.filter(id => at.has(id)), untouched = here.filter(id => recordOf(at.get(id)) === draft.records.get(id));
				if (untouched.length) await run("object.remove", { ids: untouched });
				const now = byId((await describe())?.objects), removed = untouched.filter(id => !now.has(id)), stays = untouched.filter(id => now.has(id)), changed = here.filter(id => !untouched.includes(id));
				const parts = [removed.length ? `removed ${named(removed)} (not changed since the draft)` : "", stays.length ? `could not remove ${named(stays)}` : "", changed.length ? `left ${named(changed)} (changed meanwhile)` : ""].filter(Boolean);
				return parts.length ? `The draft's stand-ins: ${parts.join("; ")}.` : "";
			});
		} catch (cause) { text = `The draft's stand-ins ${named(ids)} were left as they are (${cause?.message ?? String(cause)}).`; }
		if (text) error.message = `${error.message.replace(/\.?$/, ".")} ${text}`;
		return error;
	};
	return { onScene, onCompiled, plan, failed };
}
