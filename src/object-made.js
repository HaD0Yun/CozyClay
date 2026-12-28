// Older projects can retain object provenance without a running agent.
import { moduleKey } from "./scene-node/root-identity.js";

const NOTE_MAX = 120;
const TEXT_MAX = 80;

/** `base`, `base-2`, ... the first one no row of `existing` has, as its ID or as the cozyId agents call it by. */
export function freshObjectId(base, existing = []) {
	const ids = new Set(existing.flatMap(row => [row?.id, moduleKey(row?.id)]));
	let id = base;
	for (let n = 2; ids.has(id); n += 1) id = `${base}-${n}`;
	return id;
}

const text = (value, max) => (typeof value === "string" && value.trim() ? value.trim().slice(0, max) : undefined);

/** The made and note fields of a stored record, repaired (normalizeSceneObject): absent when it has none. */
export function madeFields(record) {
	const made = record?.made, out = {};
	if (made && typeof made === "object" && !Array.isArray(made)) {
		const fields = { by: text(made.by, 16), turn: Number.isSafeInteger(made.turn) && made.turn > 0 ? made.turn : undefined, motion: text(made.motion, TEXT_MAX), prop: text(made.prop, TEXT_MAX), card: text(made.card, TEXT_MAX) };
		const kept = Object.fromEntries(Object.entries(fields).filter(([, value]) => value !== undefined));
		if (Object.keys(kept).length) out.made = kept;
	}
	const note = text(record?.note, NOTE_MAX);
	if (note) out.note = note;
	return out;
}

const handleOf = name => String(name ?? "").normalize("NFC").trim().replace(/[^\p{L}\p{N}_]+/gu, "_").replace(/^_+|_+$/g, "");
/** The row other than `selfId` whose name `name` would be taken for (the same name, or the same handle), or null. */
export function nameHolder(rows, name, selfId = null) {
	const exact = String(name ?? "").normalize("NFC").trim(), handle = handleOf(name);
	return rows.find(row => row.id !== selfId && (String(row.name ?? "").normalize("NFC").trim() === exact || (handle && handleOf(row.name) === handle))) ?? null;
}
