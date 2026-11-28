// The made shelf: cards of objects the agent made (made-card-file.js) in the shared asset store (`cozyclay.assets`,
// scene-assets.js) under `made-` ids, after the sculpt shelf (sculpt-shelf.js). The store belongs to this browser, not
// to a project, so every project and scene sees the same cards. A card travels only as a `.cozymade.json` the user
// saves. A save of the scene object a card came from (its from) replaces that card: one card per object, no versions.
// An object id can come back on another object once the page was opened again (object-made.js), so the origin is
// trusted only for an object that was there before the save: a save of an object made just now replaces nothing,
// and a card that names its id came from an object that is gone, so that card stays and forgets its origin.
//
// While the cards are kept, the pictures and meshes their records point at are held (asset-holders.js): Manage
// storage never offers them as unused. `openDb` is injectable for the node tests.
import { deleteAsset, getAsset, listAssetIds, openAssetDb, putAsset } from "./scene-assets.js";
import { isMadeAssetId, madeCardAssetIds, madeCardFileName, madeCardRecord, MADE_CARD_TYPE, parseMadeCard, readMadeCard } from "./made-card-file.js";
import { holdAssetIds } from "./asset-holders.js";
import { saveExport } from "./export-workspace.js";
import { ko } from "./locale.js";

const listeners = new Set();
// null until the first read: the folder shows skeletons, and no asset id is offered as unused.
let cards = null;
// Held from the first read on: a module that only imports this file (a node test, a tool) holds nothing.
let holding = false;
const hold = () => { if (!holding) { holding = true; holdAssetIds(() => (cards ? cards.flatMap(madeCardAssetIds) : null)); } };

function publish(next) {
	cards = Object.freeze(next);
	for (const listener of listeners) listener();
}

/** The cards, newest first: [{ id, name, note, records, thumb, from, madeAt }], or null before the first read. */
export const madeShelfCards = () => cards;
export function subscribeMadeShelf(listener) {
	listeners.add(listener);
	return () => listeners.delete(listener);
}

async function withDb(openDb, work) {
	const db = await openDb();
	try {
		return await work(db);
	} finally {
		db?.close?.();
	}
}

const readAll = async db => (await Promise.all((await listAssetIds(db)).filter(isMadeAssetId).map(id => getAsset(db, id)))).map(readMadeCard).filter(Boolean);
const sameFrom = (a, b) => Boolean(a && b) && a.sceneId === b.sceneId && a.objectId === b.objectId;

/** Re-read every card from the store. Without IndexedDB the shelf is empty. */
export async function refreshMadeShelf({ openDb = openAssetDb } = {}) {
	hold();
	try {
		const read = await withDb(openDb, readAll);
		publish(read.sort((a, b) => (b.madeAt ?? 0) - (a.madeAt ?? 0) || a.name.localeCompare(b.name) || a.id.localeCompare(b.id)));
	} catch {
		publish([]);
	}
	return cards;
}

/**
 * Store one card; the card saved before from the same scene object (its from) goes. `fresh`: that object was made
 * just now, so a card that names its id is another object's: it stays, without its origin. A card with no from
 * replaces nothing and leaves a card of the same records as it is. Answers its id.
 */
export async function putMadeCard(card, { openDb = openAssetDb, subtle, fresh = false } = {}) {
	const record = await madeCardRecord(card, subtle);
	await withDb(openDb, async db => {
		const kept = await readAll(db), earlier = kept.filter(old => old.id !== record.id && sameFrom(old.from, card.from));
		if (card.from || !kept.some(old => old.id === record.id)) await putAsset(db, record);
		for (const old of earlier) {
			if (fresh) await putAsset(db, { ...(await madeCardRecord({ ...old, from: null }, subtle)), id: old.id });
			else await deleteAsset(db, old.id);
		}
	});
	await refreshMadeShelf({ openDb });
	return record.id;
}

export async function deleteMadeCard(id, { openDb = openAssetDb } = {}) {
	if (!isMadeAssetId(id)) return false;
	await withDb(openDb, db => deleteAsset(db, id));
	await refreshMadeShelf({ openDb });
	return true;
}

/** The stored `.cozymade.json` text of a card, or null when it is gone. */
async function madeCardText(id, { openDb = openAssetDb } = {}) {
	const record = isMadeAssetId(id) ? await withDb(openDb, db => getAsset(db, id)) : null;
	return record ? new TextDecoder().decode(record.bytes) : null;
}

/** Import `.cozymade.json` files as cards. A file is no save of a scene object here: it comes in without an origin
 *  and replaces no card. Answers a toast line naming what came in or why not. */
export async function importMadeCardFiles(files, { openDb = openAssetDb } = {}) {
	const names = [], problems = [];
	for (const file of Array.from(files ?? [])) {
		const parsed = parseMadeCard(await file.text());
		if (!parsed.ok) problems.push(`${file.name}: ${parsed.error}`);
		else {
			await putMadeCard({ ...parsed.card, from: null }, { openDb });
			names.push(parsed.card.name);
		}
	}
	if (problems.length) return ko(`Not imported — ${problems.join("; ")}`, `가져오지 못했어요 — ${problems.join("; ")}`, `未导入 — ${problems.join("; ")}`);
	return names.length ? ko(`Imported ${names.join(", ")}`, `가져옴: ${names.join(", ")}`, `已导入 ${names.join("、")}`) : "";
}

/** Save one card as `<name>.cozymade.json` through the export workspace (or a download). */
export async function exportMadeCard(card, { openDb = openAssetDb, save = saveExport } = {}) {
	const text = await madeCardText(card.id, { openDb });
	if (!text) return ko("That card is no longer on the shelf.", "이 카드는 이미 선반에 없어요.");
	const fileName = madeCardFileName(card.name);
	const result = await save(new Blob([text], { type: MADE_CARD_TYPE }), fileName);
	return ko(`Saved ${result.name ?? fileName}`, `${result.name ?? fileName} 저장됨`, `已保存 ${result.name ?? fileName}`);
}
