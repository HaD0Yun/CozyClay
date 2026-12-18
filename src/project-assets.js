// Project files and kernel captures share the same image, mesh and HDR references.
import { verifyEmbeddedAsset } from "./project.js";
import { getAsset, openAssetDb, putAsset, referencedAssetIds } from "./scene-assets.js";

/** Leave missing records to the manifest so it can identify every missing resource. */
export async function collectProjectAssets(scenes, { open = openAssetDb, read = getAsset } = {}) {
	const ids = [...referencedAssetIds(scenes)];
	if (!ids.length) return [];
	const db = await open();
	try {
		const assets = await Promise.all(ids.map(id => read(db, id)));
		return assets.filter(Boolean);
	} finally {
		db.close();
	}
}

/** Returns the ids written; skips and warns about anything it refuses. */
export async function restoreProjectAssets(project, { open = openAssetDb, put = putAsset } = {}) {
	const restored = [];
	if (!project?.assets?.length) return restored;
	try {
		const db = await open();
		try {
			const referenced = referencedAssetIds(project.scenesDocument.scenes);
			const results = await Promise.allSettled(project.assets.map(async (asset) => {
				if (!referenced.has(asset.id)) {
					console.warn(`[cozyclay] skipped embedded asset outside the project closure: ${asset.id}`);
					return;
				}
				if (!(await verifyEmbeddedAsset(asset))) {
					console.warn(`[cozyclay] skipped embedded asset with mismatched content address: ${asset.id}`);
					return;
				}
				await put(db, asset);
				restored.push(asset.id);
			}));
			for (const result of results) if (result.status === "rejected") console.warn("[cozyclay] could not restore an embedded asset", result.reason);
		} finally {
			db.close?.();
		}
	} catch (error) {
		console.warn("[cozyclay] could not open the asset store for project restore", error);
	}
	return restored;
}
