// What a closed agent turn leaves on the made shelf, and the card one scene object becomes. Pure: scene records in,
// root ids and cards out (made-autosave.js stores them, made-card-file.js is the format).
//
// The rule is one for every object, whatever it is: a root (a record with no parent in the scene) is saved when an
// object made by the agent in that turn hangs at or under it (object-made.js stamps made { by, turn } at the write
// that makes a record). The stamp is written only when a record is made, so an edit of an older object leaves no
// mark: a root whose only change in the turn was such an edit is not saved again. A copy of a card placed in the
// turn (made.card) is not something made either: its card is on the shelf already; what the turn makes new under
// the copy saves that root as any other. Left out: a hidden root, a motion's stand-in (made.motion / made.prop,
// lowvis/studio/install.js), and a record that rides a character (attach: its numbers are bone-local, they have no
// pose without the character), each with what hangs under it. A record of the turn that is gone from the scene
// (removed, or put back by a cancelled turn) has nothing to save.
import { toRootFrame } from "./kernel/page-camera.js";

const standIn = record => Boolean(record?.made?.motion || record?.made?.prop);
const leftOut = record => standIn(record) || record?.attach != null;

/** The top record above `record` (its parent chain within `byId`; a cycle ends the walk), or null when a left-out
 *  record is on the way up: what hangs under one is in no card, so it gives no root a reason to be saved. */
function rootOf(record, byId) {
	const seen = new Set();
	for (let current = record; ; current = byId.get(current.parent)) {
		if (leftOut(current)) return null;
		if (!current.parent || !byId.has(current.parent) || seen.has(current.id)) return current;
		seen.add(current.id);
	}
}

/** The root ids (scene order) the closed turn `turn` (its number, object-made.js) of `by` leaves to save. */
export function collectMadeRoots(objects, turn, by = "agent") {
	if (!Array.isArray(objects) || !Number.isSafeInteger(turn) || turn <= 0) return [];
	const rows = objects.filter(row => row && typeof row.id === "string");
	const byId = new Map(rows.map(row => [row.id, row]));
	const roots = new Set();
	for (const row of rows) {
		const root = row.made?.by === by && row.made.turn === turn && !row.made.card ? rootOf(row, byId) : null;
		if (root && root.hidden !== true) roots.add(root.id);
	}
	return rows.filter(row => roots.has(row.id)).map(row => row.id);
}

/** The root and every record under it, breadth first in scene order; a stand-in or a rider is left out with what hangs under it. */
function groupOf(rows, root) {
	const out = [root], taken = new Set([root.id]);
	for (let level = [root.id]; level.length;) {
		const next = rows.filter(row => level.includes(row.parent) && !taken.has(row.id) && !leftOut(row));
		for (const row of next) taken.add(row.id);
		out.push(...next);
		level = next.map(row => row.id);
	}
	return out;
}

/**
 * The card of the scene object `rootId` and everything under it: { name, note, records, from, madeAt }, or null when
 * the root is not in `objects`. Records lose who made them (the card's from and madeAt say it) and any travel path,
 * and their ids become links inside the card (p1, p2, ...); poses go into the root's frame (kernel/page-camera.js).
 */
export function madeCardFromRoot(objects, rootId, { sceneId, madeAt = Date.now() } = {}) {
	const rows = (Array.isArray(objects) ? objects : []).filter(row => row && typeof row.id === "string");
	const root = rows.find(row => row.id === rootId);
	if (!root) return null;
	const group = groupOf(rows, root), links = new Map(group.map((row, index) => [row.id, `p${index + 1}`]));
	const records = group.map((row, index) => {
		const { made: _made, ...rest } = row;
		return { ...rest, id: links.get(row.id), parent: index === 0 ? null : links.get(row.parent), path: null, attach: null };
	});
	return { name: root.name, note: root.note ?? "", records: toRootFrame(records), from: { sceneId: String(sceneId ?? ""), objectId: rootId }, madeAt };
}
