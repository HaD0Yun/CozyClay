import { useRef } from "react";
import { createCutoutObject, createMeshObject, CUTOUT_DEFAULT_HEIGHT, placementInFront } from "../scene-objects.js";
import { importImageFile, assetAspect } from "../scene-assets.js";
import { assetRecord, rememberAsset } from "../scene-asset-cache.js";
import { importMeshFile, compressedGlbReason, meshBoundsFromAsset, fitMeshBounds } from "../scene-mesh.js";
import { nameFromFile, persistMeshAsset } from "../domains/imported-assets.js";
import { useObjectMatte } from "../domains/use-object-matte.js";
import { useShelf } from "../shell/use-shelf.js";
import { useShelfDrop } from "../shell/use-shelf-drop.js";
import { useMatteCanvas } from "../shell/use-shelf-matte.js";
import { useAssetDrag } from "../shell/use-drag.jsx";
import { ko } from "../locale.js";

function inFront(view) {
	const camera = (view.lookThroughShot ? view.shotCamRef : view.editorCamRef).current;
	return camera ? placementInFront(camera.position, (view.lookThroughShot ? view.look : view.editorLook).current.yaw) : {};
}

async function meshSource(file, assetId) {
	if (file) {
		const result = await importMeshFile(file);
		await persistMeshAsset(result.asset);
		return result;
	}
	const asset = await assetRecord(assetId);
	if (!asset) throw new Error(ko("Missing model", "모델이 없어요", "模型不存在"));
	const compressed = compressedGlbReason(asset.bytes);
	if (compressed) throw new Error(compressed);
	const bounds = meshBoundsFromAsset(asset), fitted = bounds && fitMeshBounds(bounds);
	if (!fitted) throw new Error(ko("No geometry", "형상이 없어요", "模型没有几何数据"));
	return { asset, ...fitted };
}

export function useAssets(editor, view) {
	const { selectedSceneObject, selectedSceneObjectId, objectDomain, setToast, activeSceneId } = view;
	const shelf = useShelf({ ...view, readScenes: () => editor.read().scenes, persistMeshAsset });
	const matte = useObjectMatte({ appContext: editor.app, domain: objectDomain, selectedSceneObjectId, run: editor.perform });
	const canvas = useMatteCanvas({ ...matte, selectedSceneObject });
	const commit = apply => {
		if (editor.scene().id !== activeSceneId) throw new Error(ko("The active scene changed.", "다른 장면을 열었어요.", "当前场景已变更。"));
		return apply();
	};
	async function place({ file, assetId, placeAs, placement = inFront(view) }) {
		const mesh = placeAs === "mesh";
		const { asset, height, footprint } = mesh ? await meshSource(file, assetId)
			: { asset: file ? await rememberAsset(await importImageFile(file)) : await assetRecord(assetId) };
		if (!asset) throw new Error(ko("Missing image", "이미지가 없어요", "图片不存在"));
		const name = nameFromFile(asset.name, mesh ? ko("Model", "모델") : ko("Cutout", "컷아웃"));
		const objects = objectDomain.read();
		const object = mesh ? createMeshObject({ assetId: asset.id, name, height, footprint }, objects, placement)
			: createCutoutObject({ assetId: asset.id, name, height: CUTOUT_DEFAULT_HEIGHT, aspect: assetAspect(asset) ?? 1 }, objects, placement);
		return commit(() => view.insertObject(object));
	}
	const add = placeAs => file => file && editor.perform("asset.import", { file, placeAs });
	const importCutout = add("cutout"), importMesh = add("mesh");
	const multiple = insert => async files => { for (const file of files) await insert(file); };
	const drops = useShelfDrop({ setToast, importCutouts: multiple(importCutout), importMeshes: multiple(importMesh) });
	const spawn = placeAs => (assetId, placement) => editor.perform("asset.import", { assetId, placement, placeAs });
	const drag = useAssetDrag(() => ({
		mainPaneRef: view.mainPaneRef, lookThroughShot: view.lookThroughShot, shotCamRef: view.shotCamRef, editorCamRef: view.editorCamRef,
		spawnCharacter: view.spawnCharacter, addSceneObject: view.addSceneObject, runStudioAction: editor.perform,
		select: view.setSelectedHierarchyId, objects: objectDomain.read, notify: setToast,
		spawnCutoutAt: spawn("cutout"), spawnMeshAt: spawn("mesh"),
	}));
	return { ...drops, ...drag, ...shelf, ...canvas, ...matte, importCutout, importMesh, cutoutInputRef: useRef(null), meshInputRef: useRef(null),
		actions: { "asset.import": place, "object.matte": ({ objectId }) => matte.applyMatte(objectId, { commit }) } };
}
