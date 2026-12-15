import { useEffect, useRef, useState } from "react";
import { exportTools } from "../shell/export-tools.js";
import { exportOutput } from "../export-frame-size.js";
import { ko } from "../locale.js";

export function useExports(view) {
	const [recState, setRecState] = useState("idle");
	const [status, setExportStatus] = useState(null);
	const [exportMenuOpen, setExportMenuOpen] = useState(false);
	const exportMenuTriggerRef = useRef(null), exportShotIdRef = useRef(null);
	const recRef = useRef(null), retryExportRef = useRef(null);
	const { shots, activeShot, characters, activeChar, playbackScene, shotOutput, tlFrameCount, captureRef } = view;
	useEffect(() => () => { recRef.current?.controller.abort(); }, []);

	// The session keeps its document immutable. Each request's closures hold
	// exactly the scene, keys and shot range that were visible at submission.
	function exportRequest(kind, run, { exportShots = shots, external = false, download = true, output } = {}) {
		const context = { shots: exportShots, characters, activeId: activeChar.id, playbackScene,
			output: output ?? exportOutput(kind, shotOutput) };
		return { kind, run, context, external, download, handedOff: new Set(), format: kind === "keyframe_pack" ? "zip" : "mp4" };
	}
	function tools() {
		return exportTools({
			...view, recRef, retryExportRef, setRecState, setExportStatus, exportRequest, motion: null,
			withExportFrame: (frame, render) => view.withExportFrame(frame, render, recRef.current?.capture ?? captureRef.current),
		});
	}
	function exportVideo({ scope, shotId }) {
		const selected = shotId ? shots.find(shot => shot.id === shotId) : activeShot;
		if (scope === "shot" && !selected) throw new Error(ko("Select a shot", "샷을 선택하세요", "选择镜头"));
		const range = scope === "shot" ? { startFrame: selected.startFrame, endFrame: selected.endFrame }
			: { startFrame: 0, endFrame: Math.max(tlFrameCount - 1, ...shots.map(shot => shot.endFrame)) };
		const { executeExportRequest, runShotExport } = tools();
		return executeExportRequest(exportRequest("video", job => runShotExport(range, job)));
	}
	const stopShotRecording = (...args) => tools().stopShotRecording(...args), retryExport = (...args) => tools().retryExport(...args);
	return { stopShotRecording, retryExport, exportPhaseLabel: phase => tools().exportPhaseLabel(phase),
		exportDepthVideo: (...args) => tools().exportDepthVideo(...args), exportKeyframePacks: (...args) => tools().exportKeyframePacks(...args),
		exportRenderPasses: (...args) => tools().exportRenderPasses(...args), exportStoryboard: (...args) => tools().exportStoryboard(...args),
		downloadOtioCutList: (...args) => tools().downloadOtioCutList(...args), recState, exportMenuOpen, setExportMenuOpen, exportMenuTriggerRef, exportShotIdRef,
		exportStatus: status && { ...status, cancel: stopShotRecording, retry: retryExport },
		actions: { "export.shotVideo": exportVideo } };
}
