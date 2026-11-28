// inspect_studio's scopes "entities" and "document" with the selection of studio-read-filter.js. A call that names
// none of the selection's forms answers exactly as before (the CLI, MCP and `cclay live` read these scopes too).
import { selectRows, pickFields, unknownFields, pageRows } from "./studio-read-filter.js";

/** What a since-read adds: removed ids and the other changed parts, from the binding's change log. */
const sinceFacts = (args, log) => (args.since === undefined ? {} : { removedIds: log.removedSince(args.since), changedParts: log.partsSince(args.since) });
const noted = (told, unknown, cut) => ({ ...(Object.keys(told).length ? { selectionNotes: told } : {}), ...(unknown.length ? { unknownFields: unknown } : {}),
	...(cut ? { pageCut: "this page stops at 60000 characters; nextCursor continues" } : {}) });

/**
 * One page of entity rows. rows: the complete entity projection; map: what a row carries at the playhead (effects);
 * cursorAt(offset): the page cursor; facts: selectRows's facts; log: the change log.
 */
export function entitiesPage({ rows, args, offset, limit, map, cursorAt, facts, log }) {
	const { rows: chosen, told } = selectRows(rows, args, facts);
	const { page, cutByChars } = pageRows(chosen, offset, limit, row => pickFields(map(row), args.fields));
	const next = offset + page.length;
	// a field is unknown when no row of the scene carries it (an empty page says nothing about its fields)
	return { entities: page, total: chosen.length, nextCursor: next < chosen.length ? cursorAt(next) : null, ...sinceFacts(args, log), ...noted(told, unknownFields([...page, ...rows], args.fields), cutByChars) };
}

// ids and select alone keep the read as it was (ids there may also name a kind or the scene); these narrow it to rows
const ROW_FORMS = ["query", "near", "box", "under", "inView", "since"];
/** The document read's own arguments once a selection (a name, a region, a group, a renderer, since) has turned into ids.
 * select names the document's kinds and, here, renderers: the rows of either. */
export function documentArgs({ rows, shots, args, facts }) {
	const renderers = new Set(rows.map(row => row.renderer).filter(Boolean));
	const byRenderer = (args.select ?? []).filter(name => renderers.has(name)), kinds = (args.select ?? []).filter(name => !renderers.has(name));
	const narrowed = ROW_FORMS.some(key => args[key] !== undefined);
	if (!narrowed && !byRenderer.length) return { args, told: {} };
	// a row of a selected kind (a take is read by its character's id)
	const ofKind = row => kinds.includes(row.kind) || kinds.includes(`${row.kind}s`) || (row.kind === "character" && kinds.includes("motion"));
	const candidates = [...rows, ...shots.map(shot => ({ id: shot.id, kind: "shot", name: shot.name }))].filter(row => !byRenderer.length || byRenderer.includes(row.renderer) || ofKind(row));
	const { rows: chosen, told } = selectRows(candidates, { ...args, select: undefined }, facts);
	// a kind that holds no rows (the stage) is answered whole unless a row form narrows the read
	return { args: { ...args, select: args.select ? [...kinds, ...(byRenderer.length ? ["object"] : [])] : undefined, ids: [...chosen.map(row => row.id), ...(narrowed ? [] : kinds)] }, told };
}

/** A document read with only the asked fields of each row (id always): the set schemas stay out of such a read. */
export function documentFields(read, args, told, log) {
	const extra = { ...sinceFacts(args, log), ...noted(told, [], false) };
	if (!args.fields) return { ...read, ...extra };
	const pick = value => (Array.isArray(value) ? value.map(row => pickFields(row, args.fields)) : pickFields(value, args.fields));
	const document = Object.fromEntries(Object.entries(read.document).map(([key, value]) => [key, pick(value)]));
	const { schema: _schema, ...rest } = read;
	const values = Object.values(document).flatMap(value => (Array.isArray(value) ? value : [value]));
	const unknown = values.length ? unknownFields(values, args.fields) : []; // an empty read says nothing about its fields
	return { ...rest, document, ...extra, ...(unknown.length ? { unknownFields: unknown } : {}) };
}
