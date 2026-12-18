// The stored files the scene's objects show, for the kernel viewport (crate cc-viewport sh_assets.rs): a model
// (`mesh-` id: glTF binary, OBJ or FBX) is read by the kernel from its bytes; a picture (`img-` id, a cutout card's)
// and the pictures inside a model file are decoded here by the browser into RGBA rows with createImageBitmap. Each id
// is read from the page's asset store
// (IndexedDB) once per session; the viewport is asked to paint again when one arrives. A record whose file is not
// (yet) here draws as its grey placeholder, as before.
import { getAsset, isImageAssetId, isMeshAssetId, openAssetDb, putAsset } from "../scene-assets.js";
import { forgetSolidModel, registerSolidModel } from "./solid-kernel.js";

// The page's asset store, opened once for the panels' reads and writes (scene-asset-cache.js's record side).
let shared = null;
const store = () => (shared ??= openAssetDb());
/** id -> the stored record read or written this session; an evicted id answers null until it is stored again. */
const records = new Map(), evicted = new Set();
/** The feeders of the open viewports: a forgotten id is fed to them again when a scene names it. */
const feeders = new Set();

/** Wait for imports already started by the view, including a model's embedded pictures. */
export async function settleSceneAssets() {
	await Promise.allSettled([...feeders].flatMap(feeder => feeder.pending()));
}

/** The stored record behind an id (the bytes), read once per session; null for none or a forgotten one. */
export async function assetRecord(id) {
	if (typeof id !== "string" || !id || evicted.has(id)) return null;
	if (records.has(id)) return records.get(id);
	const record = await getAsset(await store(), id);
	if (!evicted.has(id)) records.set(id, record);
	return record;
}

/** Stores an asset already in hand (an import, an undone delete) and keeps its record; answers the stored record. The
 *  viewports read its file from the store when a scene shows it. */
export async function rememberAsset(asset) {
	const stored = await putAsset(await store(), asset);
	evicted.delete(stored.id);
	records.set(stored.id, stored);
	for (const feeder of feeders) feeder.forget(stored.id);
	return stored;
}

/** Forgets the bytes of a deleted asset: its record, the file the viewports hold, the solid the measures read. */
export function forgetAsset(id) {
	if (typeof id !== "string" || !id) return;
	evicted.add(id);
	records.delete(id);
	for (const feeder of feeders) feeder.forget(id);
	forgetSolidModel(id);
}

/** RGBA rows (top first) of picture bytes, decoded by the browser. */
async function decode(bytes, type, options = {}) {
	const bitmap = await createImageBitmap(new Blob([bytes], { type }), options);
	try {
		const canvas = new OffscreenCanvas(bitmap.width, bitmap.height);
		const context = canvas.getContext("2d", { willReadFrequently: true });
		context.drawImage(bitmap, 0, 0);
		const data = context.getImageData(0, 0, bitmap.width, bitmap.height).data;
		return { width: bitmap.width, height: bitmap.height, rgba: new Uint8Array(data.buffer, data.byteOffset, data.byteLength) };
	} finally {
		bitmap.close?.();
	}
}

/**
 * `feed(scene)` hands the kernel `assets` (view-wasm.js `assets`) the files `scene`'s objects name that it does not
 * hold yet, then calls `arrived()`. Answers the feeder; `state()` says what was handed over and what failed.
 */
export function assetFeeder(assets, arrived = () => {}) {
	const done = new Set(), failed = new Map(), pending = new Map();
	async function one(id, current) {
		const record = await getAsset(await store(), id);
		if (!current()) return;
		if (!record) throw new Error("the file is not in the asset store");
		const bytes = new Uint8Array(record.bytes);
		if (isMeshAssetId(id)) {
			const answer = assets.model(id, record.type, bytes);
			if (!answer.ok) throw new Error(answer.error);
			// the measures' solids read the same file (sight lines, contact, support)
			registerSolidModel(id, record);
			for (const { index, mime } of answer.images) {
				const picture = await decode(assets.modelImage(id, index), mime, { colorSpaceConversion: "none" });
				if (!current()) return;
				assets.texels(id, index, picture.width, picture.height, picture.rgba);
			}
		} else {
			const picture = await decode(bytes, record.type);
			if (!current()) return;
			assets.texels(id, -1, picture.width, picture.height, picture.rgba);
		}
	}
	function feed(scene) {
		if (!assets) return;
		function request(id) {
			if (done.has(id)) return;
			done.add(id);
			const current = () => pending.get(id) === load;
			const load = one(id, current).then(() => {
				if (current()) failed.delete(id);
			}, error => {
				if (!current()) return;
				failed.set(id, String(error?.message ?? error));
				console.warn(`kernel view: the file of ${id} did not reach the viewport`, error);
			}).finally(() => {
				if (!current()) return;
				pending.delete(id);
				arrived(id);
			});
			pending.set(id, load);
		}
		for (const object of Array.isArray(scene?.objects) ? scene.objects : []) {
			const id = object?.assetId;
			if ((object?.renderer === "mesh" && isMeshAssetId(id)) || (object?.renderer === "cutout" && isImageAssetId(id))) request(id);
		}
		for (const actor of Array.isArray(scene?.stage?.characters) ? scene.stage.characters : []) {
			const id = actor?.rigImport?.assetId;
			if (!actor?.hidden && isMeshAssetId(id)) request(id);
		}
	}
	/** The module lets go of the file of `id`; a later feed hands it over again. */
	function forget(id) {
		if (!done.has(id) && !failed.has(id)) return;
		pending.delete(id);
		done.delete(id);
		failed.delete(id);
		try { assets?.forget?.(id); } catch { /* the module went with the page */ }
	}
	const feeder = {
		feed, forget,
		state: () => ({ handed: [...done], failed: Object.fromEntries(failed) }),
		pending: () => [...pending.values()],
		close() { pending.clear(); feeders.delete(feeder); },
	};
	feeders.add(feeder);
	return feeder;
}
