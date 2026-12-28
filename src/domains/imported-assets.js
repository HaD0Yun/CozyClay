import { openAssetDb, putAsset } from "../scene-assets.js";

export function nameFromFile(fileName, fallback) {
	const base = String(fileName ?? "").replace(/\.[^.]+$/, "").trim();
	return base || fallback;
}

/** Store a model record straight in the asset database. Mesh bytes never go
 * through `rememberAsset`: its texture cache would try to decode them as a
 * picture. */
export async function persistMeshAsset(asset) {
	const db = await openAssetDb();
	try {
		return await putAsset(db, asset);
	} finally {
		db.close?.();
	}
}
