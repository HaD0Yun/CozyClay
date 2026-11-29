// The selection inspect_studio's scopes "entities" and "document" share: which rows (ids, query, select, a region,
// a group, what the camera sees, what changed since a revision) and which of each row's fields. Every form is
// general: a region, a group and a field list serve any kind of thing. Pure: the binding hands it the rows.

const AXES = ["x", "y", "z"];
const cm = value => Math.round(value * 100) / 100 + 0;
const pointBox = p => ({ min: p, max: p });
/** A row's world box: its bounds, else its base point. */
const boxOf = row => row?.bounds ?? (row?.position ? pointBox(row.position) : null);
const gap = (a, b) => Math.hypot(...AXES.map(k => Math.max(0, a.min[k] - b.max[k], b.min[k] - a.max[k])));
const overlaps = (a, b) => AXES.every(k => a.min[k] <= b.max[k] && b.min[k] <= a.max[k]);

/** Whether `row` belongs to the set `setId`: the scene's one grouping today is `parentId`, followed up the chain. */
function memberOf(row, setId, byId) {
	for (let at = row, hops = 0; at && hops < 64; hops += 1) {
		const parent = at.parentId ?? null;
		if (parent === setId) return true;
		at = parent ? byId.get(parent) : null;
	}
	return false;
}

/**
 * The rows the arguments select, in id order (nearest first with `near`, each then carrying distanceM), plus what the
 * engine has to say about the selection itself (`told`): an id `near` names that is not in the scene, a revision `since`
 * that precedes what the engine counted or is ahead of the scene's. rows: entity projection rows; facts:
 * { changedAt(id) -> revision | undefined, countedFrom, revision (the scene's now), inView: Set | null }.
 */
export function selectRows(rows, args, facts = {}) {
	const byId = new Map(rows.map(row => [row.id, row])), told = {};
	let wanted = rows.filter(row => (!args.ids || args.ids.includes(row.id)) && (!args.query || Boolean(row.name?.includes(args.query))));
	// select names an entity kind or a renderer here (scope document reads it as kinds of the document first)
	if (args.select?.length) wanted = wanted.filter(row => args.select.includes(row.kind) || args.select.includes(row.renderer));
	if (args.under !== undefined) wanted = wanted.filter(row => memberOf(row, args.under, byId));
	if (args.box) wanted = wanted.filter(row => { const box = boxOf(row); return box && overlaps(box, args.box); });
	if (args.inView) wanted = facts.inView ? wanted.filter(row => facts.inView.has(row.id)) : (told.inView = "no camera to look through", []);
	if (args.since !== undefined) {
		// a revision ahead of the scene's own is of another count (the editor was reloaded): nothing compares with it
		if (args.since > facts.revision) told.since = `revision ${args.since} is ahead of this scene's (${facts.revision}): another count; every row is listed`;
		// countedFrom: where the count starts; half past a revision when another scene was opened at it (a revision of the scene before says nothing here)
		else if (!(facts.countedFrom <= args.since)) told.since = Number.isInteger(facts.countedFrom) || facts.countedFrom === undefined ? `changes are counted from revision ${facts.countedFrom ?? "unknown"}; every row is listed as changed` : `this scene was opened at revision ${Math.floor(facts.countedFrom)}; every row is listed`;
		else wanted = wanted.filter(row => (facts.changedAt?.(row.id) ?? Infinity) > args.since);
	}
	let distance = null;
	if (args.near) {
		// near a thing: the gap between its box and each row's (a point is a box too: box { min, max } with min = max)
		const anchor = byId.get(args.near.id), from = anchor ? boxOf(anchor) : null;
		if (!anchor) told.near = `no entity ${args.near.id}`;
		else if (!from) told.near = `${args.near.id} has no box or position`;
		distance = new Map();
		if (from) for (const row of wanted) { const box = boxOf(row); if (box && row.id !== args.near.id) { const d = gap(from, box); if (d <= args.near.radiusM) distance.set(row.id, d); } }
		wanted = wanted.filter(row => distance.has(row.id)).sort((a, b) => distance.get(a.id) - distance.get(b.id) || (a.id < b.id ? -1 : 1));
	} else wanted.sort((a, b) => (a.id < b.id ? -1 : a.id > b.id ? 1 : 0));
	return { rows: distance ? wanted.map(row => ({ ...row, distanceM: cm(distance.get(row.id)) })) : wanted, told };
}

/** A row with only the asked keys (id always; distanceM when near measured it). */
export function pickFields(row, fields) {
	if (!fields || !row || typeof row !== "object") return row;
	return Object.fromEntries(Object.entries(row).filter(([key]) => key === "id" || key === "distanceM" || fields.includes(key)));
}
/** Asked field names no row carries: said, never silently empty. */
export const unknownFields = (rows, fields) => (fields ?? []).filter(field => !rows.some(row => row && typeof row === "object" && Object.hasOwn(row, field)));

/** A page of `rows` from `offset`: at most `limit` rows and, past the first, at most `chars` characters, so a page's
 * own continuation stays exact (a page is never cut after it is built). */
export function pageRows(rows, offset, limit, map = row => row, chars = 60_000) {
	const page = [];
	let used = 0;
	for (const row of rows.slice(offset, offset + limit).map(map)) {
		const size = JSON.stringify(row).length + 1;
		if (page.length && used + size > chars) break;
		page.push(row); used += size;
	}
	return { page, cutByChars: page.length < Math.min(limit, Math.max(0, rows.length - offset)) };
}
