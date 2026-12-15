import * as THREE from "three";
import { useEffect, useRef, useState } from "react";
import { dropAssetAt } from "../asset-drop.js";
import { ko } from "../locale.js";

export function useAssetDrag(readTarget) {
	const cancel = useRef(null);
	useEffect(() => () => cancel.current?.(), []);
	// A grabbed asset card follows the pointer as a DOM ghost; dropping over
	// the shot pane raycasts to the floor and spawns the payload there. The
	// payload carries a `kind` ('character', 'object', 'image' or 'mesh') — so one
	// drag seam serves the whole shelf.
	const [assetDrag, setAssetDrag] = useState(null);

	function beginAssetDrag(payload, event) {
		cancel.current?.();
		const start = { x: event.clientX, y: event.clientY };
		setAssetDrag({ payload, x: start.x, y: start.y });
		const onMove = (move) => setAssetDrag((drag) => (drag ? { ...drag, x: move.clientX, y: move.clientY } : drag));
		const onUp = cancel.current = (up) => {
			cancel.current = null;
			window.removeEventListener("pointermove", onMove);
			window.removeEventListener("pointerup", onUp);
			window.removeEventListener("pointercancel", onUp);
			setAssetDrag(null);
			if (!up || up.type === "pointercancel") return;
			const { mainPaneRef, lookThroughShot, shotCamRef, editorCamRef, ...target } = readTarget();
			const host = mainPaneRef.current;
			const cam = (lookThroughShot ? shotCamRef : editorCamRef).current;
			if (!host || !cam) return;
			const rect = host.getBoundingClientRect();
			if (up.clientX < rect.left || up.clientX > rect.right || up.clientY < rect.top || up.clientY > rect.bottom) return;
			const pointer = new THREE.Vector2(
				((up.clientX - rect.left) / rect.width) * 2 - 1,
				-((up.clientY - rect.top) / rect.height) * 2 + 1,
			);
			const raycaster = new THREE.Raycaster();
			raycaster.setFromCamera(pointer, cam);
			const hit = new THREE.Vector3();
			if (!raycaster.ray.intersectPlane(new THREE.Plane(new THREE.Vector3(0, 1, 0), 0), hit)) return;
			// Dispatch on the payload kind (asset-drop.js): same ray, one spawner per kind.
			dropAssetAt(payload, hit, target);
		};
		window.addEventListener("pointermove", onMove);
		window.addEventListener("pointerup", onUp);
		window.addEventListener("pointercancel", onUp);
	}
	return { assetDrag, beginAssetDrag };
}

export function AssetFeedback({ assetDrag, assetTrash, assetUndoOffered, undoDeletedAsset, deletingAssetId }) {
	return <>
		{assetTrash.length > 0 && assetUndoOffered && (
			<div className="asset-delete-toast" role="status">
				<span>{ko("Image deleted. This session can undo it.", "이미지를 삭제했어요. 이 세션에서 실행 취소할 수 있어요.")}</span>
				<button type="button" onClick={undoDeletedAsset} disabled={Boolean(deletingAssetId)}>{ko("Undo", "실행 취소")}</button>
			</div>
		)}
		{assetDrag && (
			<div className="asset-drag-ghost" style={{ left: assetDrag.x, top: assetDrag.y }} aria-hidden="true">
				{assetDrag.payload.kind === "image" && assetDrag.payload.thumb ? (
					<img className="asset-drag-ghost-thumb" src={assetDrag.payload.thumb} alt="" />
				) : (
					<span
						className="asset-card-swatch"
						data-model={assetDrag.payload.kind === "character" ? assetDrag.payload.id : undefined}
						style={assetDrag.payload.kind === "object" ? { background: assetDrag.payload.color } : undefined}
					/>
				)}
				<span>{assetDrag.payload.label}</span>
			</div>
		)}
	</>;
}
