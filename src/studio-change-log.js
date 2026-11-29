// The scene revision at which the engine last saw each row (object, character, shot) or other document part change, so
// a read can ask for what changed since a revision (inspect_studio `since`) instead of the whole scene again. The
// engine keeps the count; the model never has to remember what it was shown. Every edit counts, whoever made it:
// the model's, the user's in the editor, an installed motion. A row is stamped with the revision current when the
// binding first sees it changed, which is that edit's revision or a later one: a since-read may list a row once too
// often, never once too few. Two views of a row are counted:
// - the stored row (`note`), compared as the binding compares its domains (sameJson: the same object is not read
//   again), so an unchanged take or recipe is never serialised for this;
// - the row a model reads (`see`: the entity projection), which also carries what derives from other rows and from the
//   editor's buffers (a group's box is its parts' boxes, a character's take and rig): a part that moves changes its
//   group's row too. It is read at the end of a refresh in which an object or a character changed (`refreshed`), and
//   whenever a read answers it.
// A stamp is the revision, or the revision plus a half when the change came with no new revision (a rig that finished
// loading, the playhead): a read that answered at that revision came before it, so `since` that revision lists it.
import { sameJson } from "./same-json.js";

// The binding's domains whose rows are counted one by one, and the bucket they count in: "cast" (the authored
// characters) and "motion" (their takes) both hand the character rows.
// The document's own "characters" and "shots" parts are the same rows the binding hands as cast and shot.
const BUCKETS = { objects: "objects", cast: "characters", motion: "characters", shot: "shots", characters: "characters", shots: "shots" };

export function createChangeLog() {
	// lastAt: the revision of the refresh before; moved: an object or a character row changed in this refresh
	let from, opened = false, lastAt, moved = false, seen = new Map(), read = new Map();
	const rows = new Map(), removed = new Map(), parts = new Map();
	const stamp = (id, at) => { rows.set(id, Math.max(rows.get(id) ?? 0, at)); removed.delete(id); };
	const late = revision => revision + (lastAt === revision ? 0.5 : 0);
	/** The rows a model reads, as they are at `at`: one that differs from the last time it was seen changed by then. */
	function see(list, at) {
		const now = new Map();
		for (const row of list) {
			const text = JSON.stringify(row);
			if (read.has(row.id) && read.get(row.id) !== text) stamp(row.id, at);
			now.set(row.id, text);
		}
		read = now;
	}
	return {
		/** One refresh's changed domain at scene revision `revision`; `list`: its rows when it is a row domain. */
		note(domain, list, revision) {
			const at = late(revision), bucket = BUCKETS[domain];
			from ??= revision + (opened ? 0.5 : 0);
			if (!bucket) { parts.set(domain, at); return; }
			if (!Array.isArray(list)) return;
			const before = seen.get(bucket) ?? new Map(), after = new Map();
			for (const row of list) {
				if (!row?.id) continue;
				after.set(row.id, row);
				if (!before.has(row.id) || !sameJson(before.get(row.id), row)) stamp(row.id, at);
			}
			for (const id of before.keys()) if (!after.has(id)) { removed.set(id, at); rows.delete(id); }
			seen.set(bucket, after);
			// no entity row derives from a shot (a camera drag changes one per pointer move: nothing is read for it)
			if (bucket !== "shots") moved = true;
		},
		see,
		/** The end of one refresh: `state` (its revision), handed back. project(state): the rows a model reads. */
		refreshed(state, project) {
			if (moved) see(project(state), late(state.revision));
			moved = false; lastAt = state.revision;
			return state;
		},
		changedAt: id => rows.get(id),
		removedSince: revision => [...removed].filter(([, at]) => at > revision).map(([id]) => id).sort(),
		/** The other parts that changed (the stage, a document part): their contents are not counted row by row. */
		partsSince: revision => [...parts].filter(([, at]) => at > revision).map(([domain]) => domain).sort(),
		/** Where the count starts: a revision, or half past the one another scene or document was opened at. */
		get countedFrom() { return from; },
		/** A new count. another: the binding goes to another scene or document (a revision of the one before says nothing here). */
		reset(another = false) { from = undefined; opened = another; lastAt = undefined; moved = false; seen = new Map(); read = new Map(); rows.clear(); removed.clear(); parts.clear(); },
	};
}
