import { useEffect, useState } from "react";
import { useStudioShell } from "./studio-shell-context.js";
import { ko } from "../locale.js";
import AssetPane from "../asset-pane.jsx";
import { dropAssetAt } from "../asset-drop.js";

// #570: the object library (Content | Log) is the dock's Assets tab. It stays
// mounted while the Animation tab is up, hidden.
export default function LibrarySlot({ active = true }) {
	const {
		setBottomTab, beginAssetDrag, shelfImageIds, shelfMeshIds,
		manageAssetStorage, setManageAssetStorage, unusedAssetIds, usedAssetIds, usageCounts,
		projectAssetGraphSignature, assetTrash, deleteUnusedAsset, undoDeletedAsset, deletingAssetId,
		projectManifest, shots, selectTimelineShot,
		spawnCharacter, addSceneObject, runStudioAction, setSelectedHierarchyId, store, setToast,
	} = useStudioShell();
	const [tab, setTab] = useState("content");

	// App scans imported assets only while they are on screen.
	useEffect(() => {
		const visible = active && tab === "content";
		setBottomTab(visible ? "assets" : "timeline");
	}, [active, tab, setBottomTab]);

	// Double-click in Content: the same payloads the drag carries, placed at
	// the origin through the same drop table (asset-drop.js).
	const placeAssetAtOrigin = (payload) => dropAssetAt(payload, { x: 0, z: 0 }, {
		spawnCharacter, addSceneObject, runStudioAction, select: setSelectedHierarchyId,
		objects: () => store.objects, notify: setToast,
		spawnCutoutAt: (assetId, placement) => runStudioAction("asset.import", { assetId, placeAs: "cutout", placement }),
		spawnMeshAt: (assetId, placement) => runStudioAction("asset.import", { assetId, placeAs: "mesh", placement }),
	});

	return (
		<section className="assets-pane studio-library" aria-label={ko("Library", "라이브러리")} hidden={!active}>
			<AssetPane
				onAssetGrab={beginAssetDrag}
				onAssetPlace={placeAssetAtOrigin}
				imageAssetIds={shelfImageIds}
				meshAssetIds={shelfMeshIds}
				manageStorage={manageAssetStorage}
				onManageStorageToggle={() => setManageAssetStorage((current) => !current)}
				unusedAssetIds={unusedAssetIds}
				usedAssetIds={usedAssetIds}
				usageCounts={usageCounts}
				graphSignature={projectAssetGraphSignature}
				trashCount={assetTrash.length}
				onDeleteUnusedAsset={deleteUnusedAsset}
				onUndoDelete={undoDeletedAsset}
				deletingAssetId={deletingAssetId}
				resourceManifest={projectManifest}
				shots={shots}
				onShotOpen={selectTimelineShot}
				tab={tab}
				onTabChange={setTab}
			/>
		</section>
	);
}
