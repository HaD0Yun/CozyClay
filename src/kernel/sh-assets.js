// The stored files the scene's objects show, for the kernel viewport (crate cc-viewport sh_assets.rs): a model
// (`mesh-` id: glTF binary or OBJ) is read by the kernel from its bytes; a picture (`img-` id, a cutout card's) and
// the pictures inside a model file are decoded here by the browser into RGBA rows, as createImageBitmap decoded them
// for the three.js caches (scene-asset-cache.js, scene-mesh-cache.js). Each id is read from the page's asset store
// (IndexedDB) once per session; the viewport is asked to paint again when one arrives. A record whose file is not
// (yet) here draws as its grey placeholder, as before.
import { getAsset, isImageAssetId, isMeshAssetId, openAssetDb } from "../scene-assets.js";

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
	const done = new Set(), failed = new Map();
	let db = null;
	const store = () => (db ??= openAssetDb());
	async function one(id) {
		const record = await getAsset(await store(), id);
		if (!record) throw new Error("the file is not in the asset store");
		const bytes = new Uint8Array(record.bytes);
		if (isMeshAssetId(id)) {
			const answer = assets.model(id, record.type, bytes);
			if (!answer.ok) throw new Error(answer.error);
			for (const { index, mime } of answer.images) {
				const picture = await decode(assets.modelImage(id, index), mime, { colorSpaceConversion: "none" });
				assets.texels(id, index, picture.width, picture.height, picture.rgba);
			}
		} else {
			const picture = await decode(bytes, record.type);
			assets.texels(id, -1, picture.width, picture.height, picture.rgba);
		}
	}
	function feed(scene) {
		if (!assets) return;
		for (const object of Array.isArray(scene?.objects) ? scene.objects : []) {
			const id = object?.assetId;
			const wanted = (object.renderer === "mesh" && isMeshAssetId(id)) || (object.renderer === "cutout" && isImageAssetId(id));
			if (!wanted || done.has(id)) continue;
			done.add(id);
			one(id).then(() => { failed.delete(id); arrived(id); }, error => {
				failed.set(id, String(error?.message ?? error));
				console.warn(`kernel view: the file of ${id} did not reach the viewport`, error);
				arrived(id);
			});
		}
	}
	return { feed, state: () => ({ handed: [...done], failed: Object.fromEntries(failed) }) };
}
