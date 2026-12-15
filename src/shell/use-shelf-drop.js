import { useEffect, useEffectEvent } from "react";
import { imageFilesFromClipboard } from "../scene-assets.js";
import { ko } from "../locale.js";
import { useStageFilesDrop } from "../app-stage.jsx";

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
			// The Agent composer takes a picture pasted anywhere on it first.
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
