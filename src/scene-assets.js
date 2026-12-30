/**
 * Scene assets: the pictures and models a scene points at.
 *
 * A cutout object carries an `assetId`, never its picture. The scene document
 * is one JSON string in localStorage (`cozyclay.scenes.v2`), and a single
 * base64 PNG would exceed that budget, so the bytes live in IndexedDB keyed by
 * an id.
 *
 * The id is a SHA-256 of the bytes. Importing the same file twice stores it
 * once, a duplicated scene shares its originals, and an id keeps its meaning
 * across reload, export and machines.
 *
 * Pictures and GLB/mesh models share one store. An `img-` id is a bitmap with a
 * pixel size; a `mesh-` id is a model with no pixel size. The prefix keeps a
 * model from ever being decoded as a picture.
 *
 * Everything above the storage adapter is pure and runs in node.
 */
import { ko } from "./locale.js"; import { isHdrAssetId, normalizeHdrAsset } from "./stage-hdr.js";
// A `sculpt-` id is a sculpt card on the shelf: the user's own library, never swept.
import { isSculptAssetId, normalizeSculptAsset } from "./sculpt-shelf-file.js";
// A `made-` id is a card of an object the agent made (made-card-file.js): kept like a sculpt card, and the ids its records point at are held (asset-holders.js).
import { isMadeAssetId, normalizeMadeAsset } from "./made-card-file.js"; import { heldAssetIds } from "./asset-holders.js";

export const ASSET_ID_PREFIX = "img-";
export const MESH_ID_PREFIX = "mesh-";
// Hex characters an id keeps after its prefix: 128 bits of the digest.
const ID_HEX_LENGTH = 32;

const ASSET_DB_NAME = "cozyclay.assets";
const ASSET_DB_VERSION = 1;
const ASSET_STORE_NAME = "images";

// SVG is left out on purpose: it is a document that can carry script.
export const ASSET_IMAGE_TYPES = Object.freeze(["image/png", "image/webp", "image/jpeg", "image/gif"]);
export const ASSET_MESH_TYPES = Object.freeze(["model/gltf-binary", "model/obj", "model/fbx"]);
// The largest source file an import reads, so one drop cannot fill the store.
export const ASSET_MAX_SOURCE_BYTES = 32 * 1024 * 1024;
// The longest edge a stored picture keeps.
export const ASSET_MAX_DIMENSION = 2048;

const HEX_ONLY = /^[0-9a-f]+$/;

function isTypeIn(list, type) {
	return typeof type === "string" && list.includes(type.toLowerCase());
}

export function isSupportedImageType(type) {
	return isTypeIn(ASSET_IMAGE_TYPES, type);
}

export function isSupportedMeshType(type) {
	return isTypeIn(ASSET_MESH_TYPES, type);
}

function idFromDigest(prefix, hex) {
	if (typeof hex !== "string") return null;
	const clean = hex.trim().toLowerCase();
	if (clean.length < ID_HEX_LENGTH || !HEX_ONLY.test(clean)) return null;
	return prefix + clean.slice(0, ID_HEX_LENGTH);
}

function isPrefixedId(prefix, value) {
	if (typeof value !== "string" || !value.startsWith(prefix)) return false;
	const rest = value.slice(prefix.length);
	return rest.length === ID_HEX_LENGTH && HEX_ONLY.test(rest);
}

export function assetIdFromDigest(hex) {
	return idFromDigest(ASSET_ID_PREFIX, hex);
}

function meshIdFromDigest(hex) {
	return idFromDigest(MESH_ID_PREFIX, hex);
}

export function isImageAssetId(value) {
	return isPrefixedId(ASSET_ID_PREFIX, value);
}

export function isMeshAssetId(value) {
	return isPrefixedId(MESH_ID_PREFIX, value);
}

export function isAssetId(value) {
	return isImageAssetId(value) || isMeshAssetId(value) || isHdrAssetId(value) || isSculptAssetId(value) || isMadeAssetId(value);
}

async function sha256Hex(bytes, subtle) {
	if (typeof subtle?.digest !== "function") {
		throw new Error("SubtleCrypto is unavailable; importing images needs a secure context (https or localhost).");
	}
	let view;
	if (bytes instanceof ArrayBuffer) view = new Uint8Array(bytes);
	else if (ArrayBuffer.isView(bytes)) view = new Uint8Array(bytes.buffer, bytes.byteOffset, bytes.byteLength);
	else return null;
	const digest = new Uint8Array(await subtle.digest("SHA-256", view));
	return Array.from(digest, (byte) => byte.toString(16).padStart(2, "0")).join("");
}

export async function assetIdForBytes(bytes, subtle = globalThis.crypto?.subtle) {
	const hex = await sha256Hex(bytes, subtle);
	if (hex === null) throw new TypeError("assetIdForBytes needs an ArrayBuffer or a typed array.");
	return assetIdFromDigest(hex);
}

export async function meshIdForBytes(bytes, subtle = globalThis.crypto?.subtle) {
	const hex = await sha256Hex(bytes, subtle);
	if (hex === null) throw new TypeError("meshIdForBytes needs an ArrayBuffer or a typed array.");
	return meshIdFromDigest(hex);
}

// The stored size for a picture: the longest edge fits `max`, never enlarged.
export function downscaleTarget(width, height, max = ASSET_MAX_DIMENSION) {
	const clean = (value) => {
		const n = Math.round(Number(value));
		return Number.isFinite(n) && n > 0 ? n : 0;
	};
	const w = clean(width);
	const h = clean(height);
	if (!w || !h) return null;
	const longest = Math.max(w, h);
	if (longest <= max) return { width: w, height: h, scaled: false };
	const scale = max / longest;
	return {
		width: Math.max(1, Math.round(w * scale)),
		height: Math.max(1, Math.round(h * scale)),
		scaled: true,
	};
}

// Width over height, or null for a record with no usable pixel size (a model).
export function assetAspect(asset) {
	const usable = (size) => Number.isFinite(size) && size > 0;
	return usable(asset?.width) && usable(asset?.height) ? asset.width / asset.height : null;
}

// A stored record, repaired or rejected. The id prefix and the MIME type must agree.
export function normalizeAsset(record) {
	if (!record || typeof record !== "object" || Array.isArray(record)) return null;
	const bytes = record.bytes instanceof ArrayBuffer ? record.bytes : null;
	if (!bytes || bytes.byteLength === 0) return null;
	// An `hdr-` id is an HDR environment file (stage-hdr.js), stored verbatim.
	if (isHdrAssetId(record.id)) return normalizeHdrAsset(record, bytes);
	if (isSculptAssetId(record.id)) return normalizeSculptAsset(record, bytes);
	if (isMadeAssetId(record.id)) return normalizeMadeAsset(record, bytes);
	if (isMeshAssetId(record.id)) {
		// A model has no pixel size.
		if (!isSupportedMeshType(record.type)) return null;
		return {
			id: record.id,
			type: record.type.toLowerCase(),
			bytes,
			name: typeof record.name === "string" ? record.name : "",
			...(typeof record.role === "string" ? { role: record.role } : {}),
		};
	}
	if (!isImageAssetId(record.id) || !isSupportedImageType(record.type)) return null;
	const width = Math.round(Number(record.width));
	const height = Math.round(Number(record.height));
	if (!Number.isInteger(width) || !Number.isInteger(height) || width <= 0 || height <= 0) return null;
	return {
		id: record.id,
		type: record.type.toLowerCase(),
		width,
		height,
		bytes,
		name: typeof record.name === "string" ? record.name : "",
		...(typeof record.role === "string" ? { role: record.role } : {}),
	};
}

const IMAGE_EXTENSION = /\.(png|webp|jpe?g|gif)$/i;

/**
 * The image files of a drop or a file input, in order. A file with no type is
 * judged by its extension; a file whose type is set but unsupported is dropped.
 */
export function imageFilesFrom(transfer) {
	const out = [];
	for (const file of Array.from(transfer?.files ?? [])) {
		if (!file) continue;
		if (file.type) {
			if (isSupportedImageType(file.type)) out.push(file);
		} else if (typeof file.name === "string" && IMAGE_EXTENSION.test(file.name)) {
			out.push(file);
		}
	}
	return out;
}

/**
 * The images on a clipboard.
 *
 * "Copy image" in a browser puts the picture's BYTES on the clipboard, which is
 * why paste reaches pictures a drag cannot: dragging one out of a search result
 * hands over a URL, and a cross-origin URL cannot be read back into a canvas —
 * the matte needs pixels, so a URL would import something the editor could not
 * then cut. Bytes have no origin, so this path works on any picture the browser
 * will copy, and it is the same `File` the file dialog produces.
 *
 * A clipboard item carries no filename, so one is synthesised from its type.
 */
export function imageFilesFromClipboard(clipboardData) {
	const out = [];
	const items = Array.from(clipboardData?.items ?? []);
	for (const item of items) {
		if (item.kind !== "file") continue;
		if (!isSupportedImageType(item.type)) continue;
		const file = item.getAsFile?.();
		if (!file) continue;
		out.push(
			file.name && file.name !== "image.png"
				? file
				: new File([file], `pasted-${Date.now()}.${item.type.split("/")[1] || "png"}`, { type: item.type }),
		);
	}
	// Some browsers expose the same picture only through `files`.
	if (!out.length) return imageFilesFrom(clipboardData);
	return out;
}

// ---- import -----------------------------------------------------------------

// A re-encoded JPEG stays JPEG; every other source becomes PNG so alpha survives.
function storedTypeFor(sourceType) {
	return sourceType === "image/jpeg" ? "image/jpeg" : "image/png";
}

function defaultMakeCanvas(width, height) {
	if (typeof globalThis.OffscreenCanvas !== "function") {
		throw new Error("This browser cannot resize images (OffscreenCanvas is unavailable).");
	}
	return new globalThis.OffscreenCanvas(width, height);
}

/**
 * Decode a picture, downscale it past `maxDimension`, and hash the stored bytes.
 * The id names the STORED bytes, so a resized import differs from its source.
 */
export async function importImageFile(file, options = {}) {
	const {
		subtle = globalThis.crypto?.subtle,
		createBitmap = globalThis.createImageBitmap,
		makeCanvas = defaultMakeCanvas,
		maxDimension = ASSET_MAX_DIMENSION,
		maxSourceBytes = ASSET_MAX_SOURCE_BYTES,
	} = options;
	if (!file || typeof file.arrayBuffer !== "function") throw new TypeError("importImageFile needs a File or Blob.");
	const sourceType = typeof file.type === "string" ? file.type.toLowerCase() : "";
	if (!isSupportedImageType(sourceType)) {
		throw new Error(ko("This file is not an image CozyClay can import. Use PNG, WebP, JPEG or GIF.", "가져올 수 없는 사진 형식이에요. PNG, WebP, JPEG, GIF를 쓰세요.", "不支持的图片格式。请使用 PNG、WebP、JPEG 或 GIF。"));
	}
	if (Number(file.size) > maxSourceBytes) {
		throw new Error(ko(`This image is larger than ${maxSourceBytes / 1048576} MB.`, `사진이 ${maxSourceBytes / 1048576} MB보다 커요.`, `图片超过 ${maxSourceBytes / 1048576} MB。`));
	}
	if (typeof createBitmap !== "function") throw new Error("This browser cannot decode images.");
	const bitmap = await createBitmap(file);
	try {
		const target = downscaleTarget(bitmap?.width, bitmap?.height, maxDimension);
		if (!target) throw new Error("This image has no usable size.");
		let type = sourceType;
		let storedBytes;
		if (target.scaled) {
			const canvas = makeCanvas(target.width, target.height);
			const context = canvas.getContext("2d");
			if (!context) throw new Error("This browser has no 2D canvas context to resize the image.");
			context.drawImage(bitmap, 0, 0, target.width, target.height);
			type = storedTypeFor(sourceType);
			const blob = await canvas.convertToBlob({ type });
			storedBytes = await blob.arrayBuffer();
		} else {
			storedBytes = await file.arrayBuffer();
		}
		const asset = normalizeAsset({
			id: await assetIdForBytes(storedBytes, subtle),
			type,
			width: target.width,
			height: target.height,
			bytes: storedBytes,
			name: typeof file.name === "string" ? file.name : "",
		});
		if (!asset) throw new Error("The image could not be prepared for the set.");
		return asset;
	} finally {
		bitmap?.close?.();
	}
}

// ---- reachability -----------------------------------------------------------

export function referencedAssetIds(scenes) {
	const ids = new Set(assetUsageCounts(scenes).keys());
	// A scene's HDR environment file is held by its stage look (stage.lighting.hdr).
	for (const scene of Array.isArray(scenes) ? scenes : []) {
		// and an imported character's file by the character (character-rig.js rigImport.assetId)
		if (isHdrAssetId(scene?.stage?.lighting?.hdr)) ids.add(scene.stage.lighting.hdr); for (const c of Array.isArray(scene?.stage?.characters) ? scene.stage.characters : []) if (isMeshAssetId(c?.rigImport?.assetId)) ids.add(c.rigImport.assetId);
	}
	return ids;
}

/**
 * The number of scene objects that point at each asset. A cutout may name the
 * same image in more than one lineage field, but it is still one object's use
 * of that image; the per-object Set keeps that relationship unambiguous.
 */
export function assetUsageCounts(scenes) {
	const counts = new Map();
	for (const scene of Array.isArray(scenes) ? scenes : []) {
		for (const object of Array.isArray(scene?.objects) ? scene.objects : []) {
			const objectAssetIds = new Set();
			// A matted cutout needs all three stored images to remain editable:
			// its rendered result, original picture and matte.
			for (const assetId of [object?.assetId, object?.sourceAssetId, object?.matteAssetId]) {
				if (isAssetId(assetId)) objectAssetIds.add(assetId);
			}
			for (const assetId of objectAssetIds) counts.set(assetId, (counts.get(assetId) ?? 0) + 1);
		}
	}
	return counts;
}

/**
 * A deterministic snapshot of the asset-reference graph. This deliberately
 * preserves scene and object identity as well as every lineage edge: a usage
 * count can stay the same while a cutout is swapped or moved to another scene.
 * Invalid ids collapse to null because they are not graph edges.
 */
export function assetGraphSignature(scenes) {
	return JSON.stringify(
		(Array.isArray(scenes) ? scenes : []).map((scene) => [
			typeof scene?.id === "string" ? scene.id : null,
			(Array.isArray(scene?.objects) ? scene.objects : []).map((object) => [
				typeof object?.id === "string" ? object.id : null,
				...[object?.assetId, object?.sourceAssetId, object?.matteAssetId].map((id) => (isAssetId(id) ? id : null)),
			]),
		]),
	);
}

/**
 * Complete a destructive write only while the asset graph stays at the
 * authorized snapshot. IndexedDB commits asynchronously, so a scene edit can
 * race the transaction after the caller's pre-check; restore the record before
 * reporting a conflict.
 */
export async function deleteAssetWithGraphGuard({
	expectedGraphSignature,
	deleteRecord,
	restoreRecord,
	readGraphSignature,
}) {
	await deleteRecord();
	if (readGraphSignature() === expectedGraphSignature) return true;
	await restoreRecord();
	return false;
}

// Stored ids that nothing points at any more, ready to be swept. A sculpt card
// is referenced by no scene on purpose: the shelf, not Manage storage, deletes it (a made card too). An id a
// made card holds is not swept; while a holder has not read its store, nothing is (asset-holders.js).
export function unreachableAssetIds(storedIds, scenes) {
	const reachable = referencedAssetIds(scenes), held = heldAssetIds();
	return held ? (Array.isArray(storedIds) ? storedIds : []).filter((id) => isAssetId(id) && !isSculptAssetId(id) && !isMadeAssetId(id) && !reachable.has(id) && !held.has(id)) : [];
}

// ---- storage (IndexedDB) ----------------------------------------------------

// A readwrite transaction settles on complete, error or abort.
const committed = (tx) =>
	new Promise((resolve, reject) => {
		tx.oncomplete = () => resolve();
		tx.onerror = () => reject(tx.error);
		tx.onabort = () => reject(tx.error);
	});

const requested = (req) =>
	new Promise((resolve, reject) => {
		req.onsuccess = () => resolve(req.result);
		req.onerror = () => reject(req.error);
	});

export function openAssetDb(factory = globalThis.indexedDB) {
	if (!factory) return Promise.reject(new Error("IndexedDB is unavailable"));
	return new Promise((resolve, reject) => {
		const req = factory.open(ASSET_DB_NAME, ASSET_DB_VERSION);
		req.onupgradeneeded = () => {
			const db = req.result;
			if (!db.objectStoreNames.contains(ASSET_STORE_NAME)) db.createObjectStore(ASSET_STORE_NAME, { keyPath: "id" });
		};
		req.onsuccess = () => resolve(req.result);
		req.onerror = () => reject(req.error);
		// An older version open in another tab holds the upgrade until it closes.
		req.onblocked = () => reject(new Error("Another tab is blocking the asset database. Close it and try again."));
	});
}

export async function putAsset(db, record) {
	const asset = normalizeAsset(record);
	if (!asset) throw new TypeError("putAsset needs a record that normalizeAsset accepts.");
	const tx = db.transaction(ASSET_STORE_NAME, "readwrite");
	tx.objectStore(ASSET_STORE_NAME).put(asset);
	await committed(tx);
	return asset;
}

export async function getAsset(db, id) {
	if (!isAssetId(id)) return null;
	const tx = db.transaction(ASSET_STORE_NAME, "readonly");
	const record = await requested(tx.objectStore(ASSET_STORE_NAME).get(id));
	return record ? normalizeAsset(record) : null;
}

export async function listAssetIds(db) {
	const tx = db.transaction(ASSET_STORE_NAME, "readonly");
	const keys = await requested(tx.objectStore(ASSET_STORE_NAME).getAllKeys());
	return (keys ?? []).filter((id) => isAssetId(id));
}

export async function deleteAsset(db, id) {
	if (!isAssetId(id)) return false;
	const tx = db.transaction(ASSET_STORE_NAME, "readwrite");
	tx.objectStore(ASSET_STORE_NAME).delete(id);
	await committed(tx);
	return true;
}
