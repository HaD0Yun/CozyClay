// The made cards (made-shelf.js) for the Studio agent: their rows in the turn context's asset list, a word search
// in inspect_studio scope "catalogue", and object.add { kind: <card id> } placing a copy (made-card-place.js). The
// engine only stores, finds and places; whether a card fits a request or something new is built is the model's call.
// The shelf is read from IndexedDB; the context build is synchronous, so it reads the shelf's kept list.
import { madeShelfCards, refreshMadeShelf } from "./made-shelf.js";
import { placeMadeCard } from "./made-card-place.js";
import { madeArgs } from "./object-made.js";
import { objectFootprintBounds, setSceneObjectParent } from "./kernel/doc-store.js"; import { objectSize } from "./object-size.js";
import { withLightWarnings } from "./kernel/doc-store.js";
import { StudioProtocolError } from "./studio-agent-protocol.js";

const clip = (text, max) => [...String(text ?? "").trim()].slice(0, max).join("");
const madeRow = card => {
	const note = clip(card.note, 120);
	return { id: card.id, name: clip(card.name, 120) || card.id, type: "made", ...(note ? { note } : {}) };
};

/** The context's made rows { id, name, type: "made", note? }, newest first (the shelf's order); none before the shelf is read. */
export const madeAssetRows = (cards = madeShelfCards()) => (cards ?? []).map(madeRow);

/** Reads the shelf once when nothing has read it yet, so the first turn's context lists the cards. */
export function readMadeShelfOnce() {
	if (madeShelfCards() === null) void refreshMadeShelf();
}

/** inspect_studio { scope: "catalogue", query?, limit } made fields: the cards whose name and note hold every word of
 *  `query` (case-insensitive), newest first, at most `limit`, and how many matched but were left out. */
export function searchMadeCards({ query, limit = 12 } = {}, cards = madeShelfCards()) {
	const all = cards ?? [], words = String(query ?? "").toLowerCase().split(/\s+/).filter(Boolean);
	const matched = all.filter(card => {
		const text = `${card.name ?? ""} ${card.note ?? ""}`.toLowerCase();
		return words.every(word => text.includes(word));
	});
	const shown = matched.slice(0, limit);
	return { made: shown.map(card => ({ ...madeRow(card), parts: card.records.length })), madeLeftOut: matched.length - shown.length, madeTotal: all.length,
		...(cards ? {} : { madeShelfRead: false }) };
}

/** True when an object.add kind names a made card (made-<hash>) rather than a catalogue kind. */
export const isMadeKind = kind => typeof kind === "string" && kind.startsWith("made-");

const round = value => Math.round(value * 1000) / 1000 + 0;
/** The world box of the records' bodies (footprint turned by yaw, height upright), as width x height x depth m. */
function overallSize(records) {
	const boxes = records.filter(row => { const s = objectSize(row); return s.width > 0 || s.height > 0 || s.depth > 0; }).map(objectFootprintBounds);
	if (!boxes.length) return { width: 0, height: 0, depth: 0 };
	const span = (lo, hi) => round(Math.max(...boxes.map(b => b[hi])) - Math.min(...boxes.map(b => b[lo])));
	return { width: span("minX", "maxX"), height: span("baseY", "topY"), depth: span("minZ", "maxZ") };
}

/** object.add with a card id as its kind: the card's records as fresh objects in one write (one undo entry), each
 *  remembering the card it is a copy of (made.card), so the turn's close does not save the copy as a card again
 *  (made-card-collect.js). The answer says what landed: the root id, how many parts and the overall size. */
export function placeMadeKind(args, before, store, cards = madeShelfCards()) {
	const card = (cards ?? []).find(row => row.id === args.kind);
	if (!card) throw new StudioProtocolError("INVALID_ARGUMENT", `No made card ${clip(args.kind, 80)}: the context's assets rows of type made, and inspect_studio { scope: "catalogue", query }, list the cards there are.`, { path: "$.args.kind", rule: "unknown_card" });
	const placed = placeMadeCard(card, before, { position: args.placement ?? {}, name: args.name });
	if (placed.error) throw new StudioProtocolError("INVALID_ARGUMENT", `Made card ${card.id} cannot be placed: ${placed.error}.`, { path: "$.args.kind", rule: "card_refused" });
	const { made, ...said } = madeArgs(args);
	const records = placed.records.map((row, index) => ({ ...row, ...(index === 0 ? said : {}), made: { ...(index === 0 ? made : {}), card: card.id } }));
	const next = [...before, ...records];
	store.write(args.parent === undefined ? next : setSceneObjectParent(next, placed.rootId, args.parent));
	const size = overallSize(store.read().filter(row => records.some(made => made.id === row.id)));
	const summary = `Placed made card "${clip(card.name, 60)}" as ${placed.rootId}: ${records.length} part${records.length === 1 ? "" : "s"}, ${size.width} x ${size.height} x ${size.depth} m (width x height x depth).`;
	return withLightWarnings({ affectedIds: records.map(row => row.id), output: { card: card.id, rootId: placed.rootId, parts: records.length, size }, summary }, store.read());
}
