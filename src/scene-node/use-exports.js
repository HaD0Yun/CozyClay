import { useEffect, useRef, useState } from "react";
import { exportTools } from "../shell/export-tools.js";
import { blurmoveRefSize, createBlurmoveDecorator } from "../blurmove-ref.js";
import { ko } from "../locale.js";

export function useExports(view) {
	const [recState, setRecState] = useState("idle");
	const [status, setExportStatus] = useState(null);
	const [exportMenuOpen, setExportMenuOpen] = useState(false);
	const exportMenuTriggerRef = useRef(null), exportShotIdRef = useRef(null);
	const recRef = useRef(null), retryExportRef = useRef(null);
	const { shots, activeShot, characters, activeChar, playbackScene, shotOutput, captureRef } = view;
	useEffect(() => () => { recRef.current?.controller.abort(); }, []);

	// The session keeps its document immutable. Each request's closures hold
	// exactly the scene, keys and shot range that were visible at submission.
	function exportRequest(kind, run, { exportShots = shots, external = false, download = true, output } = {}) {
		const context = { shots: exportShots, characters, activeId: activeChar.id, playbackScene,
			output: output ?? shotOutput };
		return { kind, run, context, external, download, handedOff: new Set(), format: kind === "keyframe_pack" ? "zip" : "mp4" };
	}
	function tools() {
		return exportTools({
			...view, recRef, retryExportRef, setRecState, setExportStatus, exportRequest, motion: null,
			withExportFrame: (frame, render) => view.withExportFrame(frame, render, recRef.current?.capture ?? captureRef.current),
		});
	}
	// toCaller: the finished video goes to who asked (scene_export), not to the user's downloads.
	function exportVideo({ scope, shotId, output, toCaller = false }) {
		const selected = shotId ? shots.find(shot => shot.id === shotId) : activeShot;
		if (scope === "shot" && !selected) throw new Error(ko("Select a shot", "샷을 선택하세요", "选择镜头"));
		const { executeExportRequest, runShotExport, videoRange } = tools();
		const range = videoRange(scope === "shot" ? selected : null);
		// H.264 needs even pixel dimensions. Size the capture and encoder together.
		if (output && ![output.width, output.height].every(n => Number.isInteger(n) && n >= 2 && n <= 8192)) {
			throw new RangeError("Invalid video dimensions");
		}
		const size = output && { width: output.width - output.width % 2, height: output.height - output.height % 2 };
		return executeExportRequest(exportRequest("video", job => runShotExport({ ...range, download: !toCaller }, job),
			{ output: size, external: toCaller, download: !toCaller }));
	}
	function exportReferenceVideo() {
		if (!shots.length || recRef.current) return null;
		const { executeExportRequest, runShotExport, videoRange } = tools();
		const output = blurmoveRefSize(shotOutput.width, shotOutput.height);
		const range = videoRange();
		return executeExportRequest(exportRequest("ai_reference", job => {
			const { shots, output } = job.request.context;
			const decorate = createBlurmoveDecorator({ ...output, segmentStarts: shots.map(shot => shot.startFrame) });
			return runShotExport({ ...range, decorate, fileName: "reference.mp4" }, job);
		}, { output }));
	}
	const stopShotRecording = (...args) => tools().stopShotRecording(...args), retryExport = (...args) => tools().retryExport(...args);
	return { stopShotRecording, retryExport, exportReferenceVideo, exportPhaseLabel: phase => tools().exportPhaseLabel(phase),
		exportDepthVideo: (...args) => tools().exportDepthVideo(...args), exportKeyframePacks: (...args) => tools().exportKeyframePacks(...args),
		exportRenderPasses: (...args) => tools().exportRenderPasses(...args), exportStoryboard: (...args) => tools().exportStoryboard(...args),
		downloadOtioCutList: (...args) => tools().downloadOtioCutList(...args), recState, exportMenuOpen, setExportMenuOpen, exportMenuTriggerRef, exportShotIdRef,
		exportStatus: status && { ...status, cancel: stopShotRecording, retry: retryExport },
		actions: { "export.shotVideo": exportVideo } };
}
