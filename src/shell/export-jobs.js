import { ko } from "../locale.js";
import { startExportAttempt } from "../export-attempt.js";
import { track, trackFeature, trackActivation, shouldAskUseCase, exportFailureCode } from "../analytics.js";

export function createExportJobs(inputs) {
	const { recRef, setExportStatus, embedMode, sceneObjects, retryExportRef, setRecState, captureRef, shotCamRef,
		playgroundMode, setUseCaseAskOpen, setToast } = inputs;
	function exportRecovery(code) {
		switch (code) {
			case "unsupported_codec": return ko("MP4 encoding is unavailable. Use a current browser with H.264 WebCodecs support (such as Chrome or Edge), enable hardware acceleration, then retry.", "MP4 인코딩을 사용할 수 없어요. H.264 WebCodecs를 지원하는 최신 Chrome·Edge 등에서 하드웨어 가속을 켠 뒤 다시 시도하세요.");
			case "encode_failed": return ko("Video encoding failed. Retry the same request. If resources are tight, shorten the shot range or lower output resolution before starting a new export.", "영상 인코딩에 실패했어요. 같은 요청을 다시 시도하세요. 리소스가 부족하면 샷 범위를 줄이거나 출력 해상도를 낮춘 뒤 새로 내보내세요.");
			case "render_failed": return ko("Frame rendering failed. Let the scene finish loading, then retry. If it repeats, shorten the range or reduce output resolution for a new export.", "프레임 렌더링에 실패했어요. 장면 로딩이 끝난 뒤 다시 시도하세요. 반복되면 범위나 출력 해상도를 줄여 새로 내보내세요.");
			case "aborted": return ko("Export cancelled. No further files will be handed off.", "내보내기를 취소했어요. 더 이상 파일을 넘기지 않아요.");
			default: return ko("Export could not finish. Retry the same request. For memory or resource problems, close other heavy tabs or use a shorter range / lower output resolution in a new export.", "내보내기를 완료하지 못했어요. 같은 요청을 다시 시도하세요. 메모리·리소스 문제라면 무거운 탭을 닫거나 범위·출력 해상도를 줄여 새로 내보내세요.");
		}
	}

	function updateExportStatus(job, phase, details = {}) {
		if (recRef.current !== job) return;
		job.cancellable = details.cancellable ?? false; if (!job.controller.signal.aborted) job.attempt?.note(phase, details);
		setExportStatus({ kind: job.request.kind, phase, label: job.label, ...details });
	}

	// Yield to input between real work units, not a progress timer. This also
	// lets the preparing state render before synchronous PNG/ZIP work begins.
	function exportBoundary(job) {
		job.controller.signal.throwIfAborted();
		return new Promise((resolve) => {
			const channel = new MessageChannel();
			channel.port1.onmessage = () => { channel.port1.close(); channel.port2.close(); resolve(); };
			channel.port2.postMessage(null);
		}).then(() => job.controller.signal.throwIfAborted());
	}

	async function executeExportRequest(request) {
		// A synchronous ref, shared by ALL four kinds and retry, is authoritative.
		// React's busy state alone cannot guard two calls in the same event turn.
		if (recRef.current) {
			if (request.external) throw new Error(ko("An export is already running", "이미 내보내기 중입니다"));
			return null;
		}
		const job = { request, controller: new AbortController(), capture: null, cancellable: false, attempt: request.external ? null : startExportAttempt({ export_kind: request.kind, format: request.format, surface: embedMode ? "embed" : "studio", objects: sceneObjects.length, request }) };
		recRef.current = job;
		retryExportRef.current = request;
		setRecState("recording");
		updateExportStatus(job, "preparing", { cancellable: request.kind !== "frame" });
		try {
			await exportBoundary(job);
			if (request.context) {
				if (!captureRef.current || !shotCamRef.current) throw Object.assign(new Error("The shot renderer is not ready"), { exportFailureCode: "render_failed" });
				job.capture = captureRef.current.createExportCapture(request.context.output);
			}
			const output = await request.run(job);
			job.controller.signal.throwIfAborted();
			job.attempt?.succeed();
			updateExportStatus(job, "completed", { message: request.download
				? ko("Export completed. Check your export folder or browser downloads; the OS save is not confirmed.", "내보내기를 마쳤어요. 내보내기 폴더나 브라우저 다운로드를 확인하세요. 운영체제의 저장 완료는 확인할 수 없어요.")
				: ko("Export pipeline completed. The requesting tool handles the file handoff.", "내보내기 처리를 완료했어요. 요청한 도구에서 파일 전달을 처리합니다.") });
			if (!request.external) {
				if (request.kind === "video") { track("export:video_succeeded", { format: "mp4" }); trackFeature("export_video"); }
				if (request.kind === "depth_video") trackFeature("export_depth_video");
				if (request.kind === "keyframe_pack" || request.kind === "ai_reference") trackFeature(`export_${request.kind}`);
				if (request.kind === "frame") {
					track("export:blocking_frame_succeeded", { format: "png" });
					trackFeature("export_frame"); trackActivation("export");
				}
				// A real deliverable is the moment the use-case question is worth
				// asking; never in embeds, and only while telemetry is on.
				try {
					if (setUseCaseAskOpen && !embedMode && !playgroundMode && ["video", "frame", "depth_video"].includes(request.kind) && shouldAskUseCase()) setUseCaseAskOpen(true);
				} catch {
					// The optional question can never turn a finished export into a failure.
				}
			}
			return output;
		} catch (error) {
			const code = exportFailureCode(error, request.kind === "depth_video" ? "render_failed" : "unknown");
			job.attempt?.fail(error, code, request.handedOff.size);
			const message = exportRecovery(code);
			updateExportStatus(job, code === "aborted" ? "cancelled" : "failed", {
				code, message, retryable: !request.external, handedOff: request.handedOff.size,
			});
			setToast(message);
			if (request.external) throw error;
			return null;
		} finally {
			try { job.capture?.dispose(); }
			finally { if (recRef.current === job) recRef.current = null; setRecState("idle"); }
		}
	}

	function retryExport() {
		if (recRef.current || !retryExportRef.current || retryExportRef.current.external) return;
		return executeExportRequest(retryExportRef.current);
	}
	return { updateExportStatus, exportBoundary, executeExportRequest, retryExport };
}
