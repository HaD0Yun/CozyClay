import { useRef, useEffect, useEffectEvent } from "react";
import { CUTOUT_KIND } from "../scene-objects.js";
import { createMatteEditor } from "../matte-editor.js";
import { assetRecord } from "../scene-asset-cache.js";
import { decodeMask } from "../matte.js";

export function useMatteCanvas({ selectedSceneObject, setMatteStats, matteTolerance, matteMode }) {
	const configure = useEffectEvent(editor => {
		editor.setTolerance(matteTolerance);
		editor.setMode(matteMode);
	});
	const matteCanvasRef = useRef(null);
	const matteEditorRef = useRef(null);
	const matteCutout = selectedSceneObject?.renderer === CUTOUT_KIND ? selectedSceneObject : null;
	// The editor always works on the original photograph, so an existing cut can be reopened.
	const matteSourceId = matteCutout ? matteCutout.sourceAssetId ?? matteCutout.assetId ?? null : null;
	const matteSelectionId = matteCutout?.matteAssetId ?? "";
	// Tolerance and mode are pushed to the live editor by the panel handlers;
	// restarting here for them would throw away the painted selection.
	useEffect(() => {
		const canvas = matteCanvasRef.current;
		if (!canvas || !matteSourceId) return undefined;
		const editor = createMatteEditor(canvas, { onChange: setMatteStats });
		matteEditorRef.current = editor;
		configure(editor);
		let disposed = false;
		(async () => {
			const photo = await assetRecord(matteSourceId);
			if (disposed || !photo) return;
			await editor.load(photo);
			if (disposed || !matteSelectionId) return;
			const stored = await assetRecord(matteSelectionId);
			if (disposed || !stored) return;
			const { mask, width, height } = await decodeMask(stored);
			if (!disposed) editor.setMask(mask, width, height);
		})().catch(() => {
			if (!disposed) setMatteStats({ painted: 0, coverage: 0, zoom: 1, canUndo: false, canRedo: false });
		});
		return () => {
			disposed = true;
			editor.dispose();
			if (matteEditorRef.current === editor) matteEditorRef.current = null;
		};
	}, [matteSourceId, matteSelectionId, setMatteStats]);
	return { matteCanvasRef, matteEditorRef };
}
