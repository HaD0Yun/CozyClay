import { useEffect, useEffectEvent, useRef, useState } from "react";
import { imageFilesFromClipboard } from "../scene-assets.js";
import { ko } from "../locale.js";
import { splitDroppedFiles } from "../scene-mesh.js";

export function useShelfDrop({ setToast, importCutouts, importMeshes }) {
	const paste = useEffectEvent(importCutouts);
	// A drop zone for each surface that takes a picture (the Props branch of
	// the hierarchy, the Props inspector, the shot view itself), one per
	// surface so only the one under the cursor lights up.
	// Paste is the path to a picture on the web: "Copy image" hands over bytes,
	// while dragging one hands over a cross-origin URL the matte could never read
	// back. Bound to the document because there is no one field to focus first —
	// the gesture is "paste into the studio", not "paste into this box".
	useEffect(() => {
		const onPaste = (event) => {
			if (event.defaultPrevented) return;
			const target = event.target;
			// Never steal a paste aimed at somewhere text goes.
			if (target instanceof HTMLElement) {
				if (target.isContentEditable) return;
				if (/^(INPUT|TEXTAREA|SELECT)$/.test(target.tagName)) return;
			}
			const files = imageFilesFromClipboard(event.clipboardData);
			if (!files.length) {
				// A clipboard that carried a file but no supported image (HEIC is
				// the mainline iPhone case) gets a named rejection, not silence.
				const carriedFile = Array.from(event.clipboardData?.items ?? []).some((item) => item.kind === "file");
				if (carriedFile) setToast(ko("That picture format is not supported — use PNG, JPG, WebP or GIF", "지원하지 않는 사진 형식이에요 — PNG, JPG, WebP, GIF만 가능해요"));
				return;
			}
			event.preventDefault();
			paste(files);
		};
		document.addEventListener("paste", onPaste);
		return () => document.removeEventListener("paste", onPaste);
	}, [setToast]);

	const rejectUnsupportedDrop = (count) => setToast(ko(
		`${count} file${count > 1 ? "s" : ""} not supported — use PNG, JPG, WebP, GIF or a .glb / .obj / .fbx (iPhone HEIC photos need converting first)`,
		`파일 ${count}개는 지원하지 않아요 — PNG, JPG, WebP, GIF 또는 .glb / .obj / .fbx를 쓰세요 (iPhone HEIC 사진은 먼저 변환해야 해요)`, `${count} 个文件不受支持 — 请使用 PNG、JPG、WebP、GIF 或 .glb / .obj / .fbx（iPhone HEIC 照片需要先转换）`,
	));
	// Each surface gets its own hook so only the one under the cursor lights up.
	const dropCallbacks = { onImages: (files) => importCutouts(files), onMeshes: (files) => importMeshes(files), onRejected: rejectUnsupportedDrop };
	const propsDrop = useStageFilesDrop(dropCallbacks);
	const inspectorDrop = useStageFilesDrop(dropCallbacks);
	const viewportDrop = useStageFilesDrop(dropCallbacks);
	return { propsDrop, inspectorDrop, viewportDrop };
}

/**
 * One drop target for the inspector, the hierarchy and the viewport: pictures and model files arrive in the same
 * gesture. A GLB must not go through a picture-only drop, or it toasts as an
 * unsupported image even though the set can stand it up as a mesh.
 * `onRejected` fires only when the drop carried files and none was a picture
 * or a model; in a mixed drop the good files import and the rest are ignored.
 */
function useStageFilesDrop({ onImages, onMeshes, onRejected } = {}) {
	const [over, setOver] = useState(false);
	// enter/leave fire for every child element; a depth count keeps `over` steady
	const depth = useRef(0);
	const carriesFiles = (event) => Array.from(event?.dataTransfer?.types ?? []).includes("Files");
	return {
		over,
		handlers: {
			onDragEnter(event) {
				if (!carriesFiles(event)) return;
				event.preventDefault();
				depth.current += 1;
				setOver(true);
			},
			onDragOver(event) {
				if (!carriesFiles(event)) return;
				event.preventDefault();
				event.dataTransfer.dropEffect = "copy";
			},
			onDragLeave() {
				depth.current = Math.max(0, depth.current - 1);
				if (depth.current === 0) setOver(false);
			},
			onDrop(event) {
				const { images = [], meshes = [] } = splitDroppedFiles(event.dataTransfer) ?? {};
				depth.current = 0;
				setOver(false);
				if (images.length === 0 && meshes.length === 0) {
					const dropped = event.dataTransfer?.files?.length ?? 0;
					if (dropped > 0) onRejected?.(dropped);
					return;
				}
				event.preventDefault();
				event.stopPropagation();
				void (async () => {
					if (images.length) await onImages?.(images);
					if (meshes.length) await onMeshes?.(meshes);
				})();
			},
		},
	};
}
