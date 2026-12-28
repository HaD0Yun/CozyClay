import { useState } from "react";
import { assetRecord, rememberAsset } from "../scene-asset-cache.js";
import { ko } from "../locale.js";
import { CUTOUT_KIND, updateSceneObject } from "../scene-objects.js";
import { cutOutBackground, maskAsset } from "../matte.js";
import { StudioProtocolError } from "../studio-error-codes.js";

export function useObjectMatte({ appContext, domain, selectedSceneObjectId, run }) {
	// Colour tolerance of the background matte: how far from the picked wall
	// colour a pixel may stray and still count as wall.
	const [matteTolerance, setMatteTolerance] = useState(0.18);

	const [matteBrush, setMatteBrush] = useState(18);

	// Edge cleanup for the cut: shrink eats the blended rim, feather softens
	// what is left. Both ride into applyMask; the defaults match applyMask's.
	const [matteShrink, setMatteShrink] = useState(1);

	const [matteFeather, setMatteFeather] = useState(1);

	const [matteMode, setMatteMode] = useState("paint");

	const [matteStats, setMatteStats] = useState({ painted: 0, coverage: 0, zoom: 1, canUndo: false, canRedo: false });

	const [matteBusy, setMatteBusy] = useState(false);

	/**
	 * Apply what the background editor shows. Nothing is destroyed: the card
	 * keeps the original photo (`sourceAssetId`), the painted selection
	 * (`matteAssetId`) and the rendered cut (`assetId`), so the next edit
	 * starts from the original with the selection already on it.
	 *
	 * Trimming the empty margin changes the card's height. The trim's scale is
	 * stored (`matteScale`) rather than multiplied into the height, so cutting
	 * the same card again does not compound.
	 */
	async function applyMatte(id = selectedSceneObjectId, commandContext) {
		if (!commandContext) return run("object.matte", { objectId: id });
		const object = domain.read().find((item) => item.id === id) ?? null;
		const options = appContext.shared.matteEditorRef.current?.options();
		// With nothing painted, nothing was asked for: refuse rather than guess
		// what the background is.
		if (!object || object.renderer !== CUTOUT_KIND || !options || matteBusy) throw new StudioProtocolError("TARGET_NOT_READY", "Select a cutout with a painted matte first.");
		setMatteBusy(true);
		try {
			const source = await assetRecord(object.sourceAssetId || object.assetId);
			if (!source) throw new Error(ko("its picture is missing from the store", "사진이 저장소에 없어요"));
			const [cut, matte] = await Promise.all([
				cutOutBackground(source, { mask: options.mask, shrink: matteShrink, feather: matteFeather }),
				maskAsset(options.mask, { width: options.maskWidth, height: options.maskHeight, name: `${source.name || "cutout"} matte` }),
			]);
			await Promise.all([
				rememberAsset({ ...cut.asset, role: "derived" }),
				rememberAsset({ ...matte, role: "derived" }),
			]);
			const fullFrameHeight = object.height / (object.matteScale || 1);
			commandContext.commit(() => domain.write(objects => updateSceneObject(objects, object.id, {
				assetId: cut.asset.id,
				sourceAssetId: source.id,
				matteAssetId: matte.id,
				matteScale: cut.heightScale,
				aspect: cut.asset.width / cut.asset.height,
				height: fullFrameHeight * cut.heightScale,
			})));
			const removed = Math.round(cut.removed * 100);
			appContext.notify(ko(`${object.name}: background removed (${removed}%) — the original and the painted selection are kept`,
				`${object.name}: 배경 제거됨 (${removed}%) — 원본과 칠한 선택 영역은 그대로 남아요`,
				`${object.name}：已移除背景（${removed}%）— 原图和绘制的选区都已保留`));
			return { objectId: object.id };
		} catch (error) {
			throw new StudioProtocolError(error.code ?? "TARGET_NOT_READY", `Could not remove the background: ${error.message}`);
		} finally {
			setMatteBusy(false);
		}
	}
	return { matteTolerance, setMatteTolerance, matteBrush, setMatteBrush, matteShrink, setMatteShrink,
		matteFeather, setMatteFeather, matteMode, setMatteMode, matteStats, setMatteStats, matteBusy, applyMatte };
}
