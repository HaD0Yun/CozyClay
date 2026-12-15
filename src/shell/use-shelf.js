import { useAssetShelf } from "../use-asset-shelf.js";
import { useEffect, useEffectEvent } from "react";
import { derivedAssetIds, sourceAssetIds } from "../asset-shelf.js";
import { openAssetDb, getAsset, putAsset, listAssetIds, assetUsageCounts, isImageAssetId, isMeshAssetId, unreachableAssetIds, assetGraphSignature, deleteAssetWithGraphGuard, deleteAsset, isSupportedMeshType } from "../scene-assets.js";
import { isMadeAssetId } from "../made-card-file.js";
import { ko } from "../locale.js";
import { evictAssetTexture, rememberAsset } from "../scene-asset-cache.js";
import { evictMeshScene } from "../scene-mesh-cache.js";
import { refreshMadeShelf } from "../made-shelf.js";

export function useShelf({ scenes, activeSceneId, sceneObjects, readScenes, bottomTab, setToast, persistMeshAsset }) {
	const shelf = useAssetShelf({ scenes, activeSceneId, sceneObjects });
	const { setShelfImageIds, setShelfMeshIds, setUnusedAssetIds, setUsedAssetIds, setUsageCounts, assetShelfScanTokenRef,
		legacyDerivedIdsRef, assetTrash, setAssetTrash, setAssetUndoOffered, deletingAssetId, setDeletingAssetId,
		projectCutoutLineage, projectAssetGraphSignature } = shelf;
	const currentScenes = useEffectEvent(readScenes);
	useEffect(() => {
		const ids = derivedAssetIds(currentScenes());
		for (const id of ids) legacyDerivedIdsRef.current.add(id);
		if (ids.size === 0) return;
		let db = null;
		async function backfillLegacyAssetRoles() {
			try {
				db = await openAssetDb();
				for (const id of ids) {
					const record = await getAsset(db, id);
					if (!record || record.role === "derived") continue;
					await putAsset(db, { ...record, role: "derived" });
				}
			} catch (error) {
				console.warn("Could not backfill legacy asset roles", error);
			} finally {
				db?.close?.();
			}
		}
		void backfillLegacyAssetRoles();
	}, [projectCutoutLineage, legacyDerivedIdsRef]);
	async function refreshAssetShelf(isAlive = () => true) {
		const scanToken = ++assetShelfScanTokenRef.current;
		const current = () => isAlive() && scanToken === assetShelfScanTokenRef.current;
		let db = null;
		try {
			db = await openAssetDb();
			const stored = await listAssetIds(db);
			const records = await Promise.all(stored.map((id) => getAsset(db, id)));
			const derivedIds = new Set([
				...legacyDerivedIdsRef.current,
				...records.filter((record) => record?.role === "derived").map((record) => record.id),
			]);
			// The active scene's live objects, shots and stage override its saved snapshot. That includes an unsaved matte
			// or cutout edit, and a character imported this session, in the reachability closure.
			const allScenes = readScenes();
			const latestUsageCounts = assetUsageCounts(allScenes);
			const latestUsedAssetIds = stored.filter((id) => latestUsageCounts.has(id));
			if (!current()) return;
			const sourceIds = sourceAssetIds(stored, allScenes, derivedIds);
			setShelfImageIds(sourceIds.filter((id) => isImageAssetId(id)));
			setShelfMeshIds(sourceIds.filter((id) => isMeshAssetId(id)));
			setUnusedAssetIds([...unreachableAssetIds(stored, allScenes), ...stored.filter(isMadeAssetId)]); // a made card is used by no scene: listed, never swept
			setUsedAssetIds(latestUsedAssetIds);
			setUsageCounts(latestUsageCounts);
		} catch {
			// No IndexedDB means no imports can exist either; both honest views are
			// empty rather than presenting an unverifiable deletion target.
			if (current()) {
				setShelfImageIds([]);
				setShelfMeshIds([]);
				setUnusedAssetIds([]);
				setUsedAssetIds([]);
				setUsageCounts(new Map());
			}
		} finally {
			db?.close?.();
		}
	}
	const scan = useEffectEvent(refreshAssetShelf);
	useEffect(() => {
		if (bottomTab !== "assets") return undefined;
		let alive = true;
		void scan(() => alive);
		return () => {
			alive = false;
		};
	}, [bottomTab, activeSceneId, projectAssetGraphSignature]);

	async function deleteUnusedAsset(id, expectedUsageCount, expectedGraphSignature) {
		if (deletingAssetId) return false;
		setDeletingAssetId(id);
		let db = null;
		let deleted = false;
		let graphConflict = false;
		try {
			db = await openAssetDb();
			const stored = await listAssetIds(db);
			const record = await getAsset(db, id);
			if (!record) {
				setToast(ko("That image is no longer in storage", "이 이미지는 이미 저장소에 없습니다"));
				return false;
			}
			// Rebuild this at the destructive boundary rather than trusting the
			// displayed list: a just-created cutout can make its image reachable.
			const allScenes = readScenes();
			const currentUsageCount = assetUsageCounts(allScenes).get(id) ?? 0;
			const currentGraphSignature = assetGraphSignature(allScenes);
			if (expectedUsageCount !== undefined && (!Number.isInteger(expectedUsageCount) || expectedUsageCount !== currentUsageCount)) {
				setToast(ko("This image's usage changed, so it was not deleted. Please review it again.", "이 이미지의 사용량이 바뀌어서 삭제하지 않았어요. 다시 확인해 주세요."));
				return false;
			}
			if (expectedGraphSignature !== undefined && expectedGraphSignature !== currentGraphSignature) {
				setToast(ko("This image's scene references changed, so it was not deleted. Please review it again.", "이 이미지의 씬 참조가 변경되어 삭제하지 않았어요. 다시 확인해 주세요."));
				return false;
			}
			if (currentUsageCount > 0 && expectedUsageCount === undefined) {
				setToast(ko("That image is used by a scene and was not deleted", "이 이미지는 씬에서 사용 중이어서 삭제하지 않았어요"));
				return false;
			}
			if (currentUsageCount === 0 && !isMadeAssetId(id) && !unreachableAssetIds(stored, allScenes).includes(id)) {
				setToast(ko("That image is now used by a scene and was not deleted", "이 이미지는 이제 씬에서 사용 중이어서 삭제하지 않았어요"));
				return false;
			}
			const authorizedGraph = expectedGraphSignature ?? currentGraphSignature;
			const committed = await deleteAssetWithGraphGuard({
				expectedGraphSignature: authorizedGraph,
				deleteRecord: () => deleteAsset(db, id),
				restoreRecord: () => putAsset(db, record),
				readGraphSignature: () => {
					return assetGraphSignature(readScenes());
				},
			});
			if (!committed) {
				graphConflict = true;
				setToast(ko("The scene changed while deleting, so the image was kept. Please review storage again.", "삭제하는 동안 씬이 변경되어 이미지를 보존했어요. 저장소를 다시 확인해 주세요."));
				return false;
			}
			evictAssetTexture(id);
			evictMeshScene(id);
			setAssetTrash((current) => [...current.filter((asset) => asset.id !== record.id), record]);
			setAssetUndoOffered(true);
			deleted = true; if (isMadeAssetId(id)) await refreshMadeShelf(); // the shelf, the agent's list and the ids the cards hold follow the store
			return true;
		} catch (error) {
			setToast(ko(`Could not delete that image — ${error.message}`, `그림을 지우지 못했어요 — ${error.message}`, `无法删除该图片 — ${error.message}`));
			return false;
		} finally {
			db?.close?.();
			if (deleted || graphConflict) await refreshAssetShelf();
			setDeletingAssetId(null);
		}
	}

	async function undoDeletedAsset() {
		const record = assetTrash.at(-1);
		if (!record || deletingAssetId) return;
		setDeletingAssetId(record.id);
		let restored = false;
		try {
			if (isMeshAssetId(record.id) || isSupportedMeshType(record.type) || isMadeAssetId(record.id)) {
				await persistMeshAsset(record);
			} else {
				await rememberAsset(record);
			}
			setAssetTrash((current) => current.filter((asset) => asset.id !== record.id));
			setAssetUndoOffered(false);
			restored = true; if (isMadeAssetId(record.id)) await refreshMadeShelf();
			setToast(ko(`${record.name || "Image"} restored`, `${record.name || "그림"} 복원됨`, `已恢复${record.name || "图片"}`));
		} catch (error) {
			setToast(ko(`Could not restore that image — ${error.message}`, `그림을 복원하지 못했어요 — ${error.message}`, `无法恢复该图片 — ${error.message}`));
		} finally {
			if (restored) await refreshAssetShelf();
			setDeletingAssetId(null);
		}
	}
	return { ...shelf, deleteUnusedAsset, undoDeletedAsset };
}
