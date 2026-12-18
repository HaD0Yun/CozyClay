// A made card: an object the agent made, kept in the shared asset store (`cozyclay.assets`, scene-assets.js) under
// a `made-` id, and the `.cozymade.json` file that carries one between browsers. Pure: no IndexedDB, no three.js,
// so scene-assets.js, the node tests and the shelf (made-shelf.js) read one truth. Shaped after the sculpt card
// (sculpt-shelf-file.js): the stored bytes ARE the file,
//   { "format": "cozymade", "version": 1, "name", "note", "records", "thumb"?, "from"?: { sceneId, objectId }, "madeAt"? }
// records: the root scene record first and every record under it (parent chain), as the scene stores them, with
// poses in the root's frame (kernel/page-camera.js) and ids that are only links inside the card (p1, p2, ...). The id is
// the SHA-256 of the records, so the same object saved twice keeps one card. from: the scene object it was saved
// from, so a later save of that object replaces its card (made-shelf.js); a card with none (an imported file, or
// one whose object is gone and its id taken by another) is replaced by no save.

const MADE_CARD_FORMAT = "cozymade";
const MADE_CARD_VERSION = 1;
export const MADE_CARD_TYPE = "application/vnd.cozyclay.made+json";
const MADE_FILE_SUFFIX = ".cozymade.json";
const MADE_ID = /^made-[0-9a-f]{32}$/;
const MAX_FILE_CHARS = 4 * 1024 * 1024;
const MAX_THUMB_CHARS = 1024 * 1024;
const MAX_RECORDS = 400;
const THUMB = /^data:image\/(png|jpeg|webp);base64,[A-Za-z0-9+/]+=*$/;
const TEXT_MAX = 120;
const ID_MAX = 200;
const POSE_FIELDS = ["x", "y", "z", "rot", "rotX", "rotZ", "scaleX", "scaleY", "scaleZ"];
// the asset ids a record can point at (scene-assets.js assetUsageCounts reads the same three)
const ASSET_FIELDS = ["assetId", "sourceAssetId", "matteAssetId"];

export const isMadeAssetId = value => typeof value === "string" && MADE_ID.test(value);

const cleanText = value => (typeof value === "string" ? value.trim().slice(0, TEXT_MAX) : "");
const cleanThumb = thumb => (typeof thumb === "string" && thumb.length <= MAX_THUMB_CHARS && THUMB.test(thumb) ? thumb : null);
const isPlain = value => Boolean(value) && typeof value === "object" && !Array.isArray(value);
const isId = value => typeof value === "string" && value.length > 0 && value.length <= ID_MAX;

/** JSON with every object's keys sorted: the text the id is taken over, so key order never splits one card in two. */
function canonical(value) {
	if (Array.isArray(value)) return `[${value.map(canonical).join(",")}]`;
	if (isPlain(value)) return `{${Object.keys(value).sort().filter(key => value[key] !== undefined).map(key => `${JSON.stringify(key)}:${canonical(value[key])}`).join(",")}}`;
	return JSON.stringify(value ?? null);
}

/** The records checked as a whole, never repaired: { ok: true, records } or { ok: false, error }. */
function checkRecords(records) {
	if (!Array.isArray(records) || !records.length) return { ok: false, error: "records: there are none" };
	if (records.length > MAX_RECORDS) return { ok: false, error: `records: ${records.length} is more than ${MAX_RECORDS}` };
	const seen = new Set();
	for (const [index, record] of records.entries()) {
		const at = `records[${index}]`;
		if (!isPlain(record)) return { ok: false, error: `${at}: not an object` };
		if (!isId(record.id) || seen.has(record.id)) return { ok: false, error: `${at}.id: missing or repeated` };
		if (typeof record.renderer !== "string" || !record.renderer) return { ok: false, error: `${at}.renderer: missing` };
		const bad = POSE_FIELDS.find(field => record[field] !== undefined && !Number.isFinite(record[field]));
		if (bad) return { ok: false, error: `${at}.${bad}: not a number` };
		// the root first; every other record hangs off one before it, so the links form one tree
		if (index === 0 ? record.parent != null : !seen.has(record.parent)) return { ok: false, error: `${at}.parent: ${index === 0 ? "the root has a parent" : "not a record before it"}` };
		if (record.attach != null) return { ok: false, error: `${at}.attach: a card record rides no character` };
		seen.add(record.id);
	}
	return { ok: true, records: structuredClone(records) };
}

function checkFrom(from) {
	return isPlain(from) && isId(from.sceneId) && isId(from.objectId) ? { sceneId: from.sceneId, objectId: from.objectId } : null;
}

function cardFields(data) {
	const checked = checkRecords(data?.records);
	if (!checked.ok) return checked;
	const from = data.from == null ? null : checkFrom(data.from);
	if (data.from != null && !from) return { ok: false, error: "from: needs the sceneId and objectId it was saved from" };
	const madeAt = Number.isSafeInteger(data.madeAt) && data.madeAt > 0 ? data.madeAt : null;
	return { ok: true, card: { name: cleanText(data.name) || cleanText(checked.records[0].name) || "Made", note: cleanText(data.note), records: checked.records, thumb: cleanThumb(data.thumb), from, madeAt } };
}

/** The `.cozymade.json` text of a card. Throws when the card is refused. */
export function serializeMadeCard(card) {
	const fields = cardFields(card);
	if (!fields.ok) throw new TypeError(`Made card refused at ${fields.error}`);
	const { name, note, records, thumb, from, madeAt } = fields.card;
	const text = JSON.stringify({ format: MADE_CARD_FORMAT, version: MADE_CARD_VERSION, name, note, records, ...(thumb ? { thumb } : {}), ...(from ? { from } : {}), ...(madeAt ? { madeAt } : {}) });
	// what parseMadeCard would not read back is not written: a stored card must show on the shelf
	if (text.length > MAX_FILE_CHARS) throw new TypeError("Made card refused: it is too large to be read back");
	return text;
}

/**
 * Read a `.cozymade.json` text: { ok: true, card: { name, note, records, thumb, from, madeAt } } or { ok: false, error }
 * with a sentence for the user. The records are checked as a whole, never repaired; a bad thumbnail is dropped.
 */
export function parseMadeCard(text) {
	if (typeof text !== "string" || !text.trim()) return { ok: false, error: "the file is empty" };
	if (text.length > MAX_FILE_CHARS) return { ok: false, error: "the file is too large to be a made card" };
	let data;
	try {
		data = JSON.parse(text);
	} catch {
		return { ok: false, error: "the file is not JSON" };
	}
	if (!isPlain(data) || data.format !== MADE_CARD_FORMAT) return { ok: false, error: `the file is not a ${MADE_FILE_SUFFIX} made card` };
	if (data.version !== MADE_CARD_VERSION) return { ok: false, error: `card version ${JSON.stringify(data.version)} is not supported (expected ${MADE_CARD_VERSION})` };
	const fields = cardFields(data);
	return fields.ok ? fields : { ok: false, error: `the card is refused at ${fields.error}` };
}

async function sha256Hex(text, subtle) {
	if (!subtle?.digest) throw new Error("SubtleCrypto is unavailable — a secure context is required to save a made card");
	const digest = await subtle.digest("SHA-256", new TextEncoder().encode(text));
	return Array.from(new Uint8Array(digest), byte => byte.toString(16).padStart(2, "0")).join("");
}

/** The asset-store record of a card: the file text as bytes, under its records' id. */
export async function madeCardRecord(card, subtle = globalThis.crypto?.subtle) {
	const text = serializeMadeCard(card);
	const { name, records } = JSON.parse(text);
	const id = `made-${(await sha256Hex(canonical(records), subtle)).slice(0, 32)}`;
	const bytes = new TextEncoder().encode(text);
	return { id, type: MADE_CARD_TYPE, name, bytes: bytes.buffer.slice(bytes.byteOffset, bytes.byteOffset + bytes.byteLength) };
}

/** normalizeAsset's branch for a `made-` id: the bytes must parse as a card. */
export function normalizeMadeAsset(record, bytes) {
	if (record.type !== MADE_CARD_TYPE) return null;
	const parsed = parseMadeCard(new TextDecoder().decode(bytes));
	return parsed.ok ? { id: record.id, type: MADE_CARD_TYPE, bytes, name: parsed.card.name } : null;
}

/** A stored card record as the shelf shows it, or null when it does not read. */
export function readMadeCard(record) {
	if (!isMadeAssetId(record?.id) || !(record.bytes instanceof ArrayBuffer)) return null;
	const parsed = parseMadeCard(new TextDecoder().decode(record.bytes));
	return parsed.ok ? { id: record.id, ...parsed.card } : null;
}

/** The stored asset ids (pictures, meshes) a card's records point at: they must outlive the scenes while it is kept. */
export function madeCardAssetIds(card) {
	return (card?.records ?? []).flatMap(record => ASSET_FIELDS.map(field => record?.[field]).filter(id => typeof id === "string" && id));
}

/** A file name for the card's export: its name, kept to safe characters. */
export function madeCardFileName(name) {
	const stem = cleanText(name).replace(/[^\p{L}\p{N} _-]+/gu, "").trim().replace(/\s+/g, "-") || "made";
	return `${stem}${MADE_FILE_SUFFIX}`;
}
