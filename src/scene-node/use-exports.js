import { useEffect, useRef, useState } from "react";
import { blurmoveRefSize, createBlurmoveDecorator } from "../blurmove-ref.js";
import { ko } from "../locale.js";

export function useExports(view) {
	const exportToolsModuleRef = useRef(null);
	function loadExportToolsModule() {
		return (exportToolsModuleRef.current ??= import("../shell/export-tools.js"));
	}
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
	function tools(module) {
		return module.exportTools({
			...view, recRef, retryExportRef, setRecState, setExportStatus, exportRequest, motion: null,
			withExportFrame: (frame, render) => view.withExportFrame(frame, render, recRef.current?.capture ?? captureRef.current),
		});
	}
	function withTools(run) {
		return loadExportToolsModule().then(module => run(tools(module)));
	}
	// toCaller: the finished video goes to who asked (scene_export), not to the user's downloads.
	function exportVideo({ scope, shotId, output, toCaller = false }) {
		const selected = shotId ? shots.find(shot => shot.id === shotId) : activeShot;
		if (scope === "shot" && !selected) throw new Error(ko("Select a shot", "샷을 선택하세요", "选择镜头"));
		return withTools(({ executeExportRequest, runShotExport, videoRange }) => {
			const range = videoRange(scope === "shot" ? selected : null);
			// H.264 needs even pixel dimensions. Size the capture and encoder together.
			if (output && ![output.width, output.height].every(n => Number.isInteger(n) && n >= 2 && n <= 8192)) {
				throw new RangeError("Invalid video dimensions");
			}
			const size = output && { width: output.width - output.width % 2, height: output.height - output.height % 2 };
			return executeExportRequest(exportRequest("video", job => runShotExport({ ...range, download: !toCaller }, job),
				{ output: size, external: toCaller, download: !toCaller }));
		});
	}
	function exportReferenceVideo() {
		if (!shots.length || recRef.current) return null;
		return withTools(({ executeExportRequest, runShotExport, videoRange }) => {
			const output = blurmoveRefSize(shotOutput.width, shotOutput.height);
			const range = videoRange();
			return executeExportRequest(exportRequest("ai_reference", job => {
				const { shots, output } = job.request.context;
				const decorate = createBlurmoveDecorator({ ...output, segmentStarts: shots.map(shot => shot.startFrame) });
				return runShotExport({ ...range, decorate, fileName: "reference.mp4" }, job);
			}, { output }));
		});
	}
	function stopShotRecording() {
		const job = recRef.current;
		if (!job?.cancellable) return;
		job.controller.abort();
		job.cancellable = false;
		setExportStatus(previous => previous?.kind === job.request.kind ? { ...previous, phase: "preparing", cancellable: false, message: ko("Cancelling at the current work boundary…", "현재 작업 경계에서 취소 중…") } : previous);
	}
	function retryExport(...args) { return withTools(toolset => toolset.retryExport(...args)); }
	function exportPhaseLabel(phase) {
		return ({ preparing: ko("Preparing", "준비 중"), encoding: ko("Encoding", "인코딩 중"),
			finalizing: ko("Finalizing", "마무리 중"), completed: ko("Completed", "완료"),
			failed: ko("Failed", "실패"), cancelled: ko("Cancelled", "취소됨") })[phase] ?? "";
	}
	return { stopShotRecording, retryExport, exportReferenceVideo, exportPhaseLabel,
		exportDepthVideo: (...args) => withTools(toolset => toolset.exportDepthVideo(...args)),
		exportKeyframePacks: (...args) => withTools(toolset => toolset.exportKeyframePacks(...args)),
		exportRenderPasses: (...args) => withTools(toolset => toolset.exportRenderPasses(...args)),
		exportStoryboard: (...args) => withTools(toolset => toolset.exportStoryboard(...args)),
		downloadOtioCutList: (...args) => withTools(toolset => toolset.downloadOtioCutList(...args)), recState, exportMenuOpen, setExportMenuOpen, exportMenuTriggerRef, exportShotIdRef,
		exportStatus: status && { ...status, cancel: stopShotRecording, retry: retryExport },
		actions: { "export.shotVideo": exportVideo } };
}
