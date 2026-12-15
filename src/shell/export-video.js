import { timelineContentExtent } from "../timeline-extent.js";
import { shotAtFrame, shotIndexAtFrame } from "../cuts.js";
import { sampleAt } from "../sample-at.js";
import { placementAt } from "../root-path.js";
import { bodyScale } from "../lowvis/studio/figure.js";
import { burnInRgba, reviewSlate } from "../review-burn-in.js";
import { TIMELINE_FPS } from "../app-stage.jsx";
import { focusDistance } from "../camera-optics.js";
import { renderPass } from "../render-passes.js";
import { surveyedDepthPlate, PLATE_PASS, depthRangeOverFrames, createDepthSoftener, DEPTH_SOFTEN_PX } from "../depth-plate.js";
import { exportOffscreenVideo } from "../offscreen-export.js";
import { saveExport } from "../export-workspace.js";
import { ko } from "../locale.js";

export function createVideoExports(inputs) {
	const { characters, activeChar, motion, tlFrameCount, recRef, shots, playbackScene, sceneObjects, shotOutput,
		projectName, withExportFrame, shotCamRef, updateExportStatus, exportBoundary, executeExportRequest,
		exportRequest, moveSequence, setRecordedVideoName, setToast, tlFrame } = inputs;
	function currentRecordFrameCount() {
		const contentExtent = timelineContentExtent(
			characters,
			activeChar.id,
			motion,
			null,
		);
		// Camera-only scenes still use their authored production duration. Once
		// motion exists, content is the authoritative record
		// range even if an older timeline count was left behind.
		return contentExtent > 0 ? contentExtent : tlFrameCount;
	}

	function exportReviewDecoration(frame, pixels) {
		const context = recRef.current?.request.context;
		const shotForFrame = shotAtFrame(context?.shots ?? shots, frame);
		if (!shotForFrame?.review?.burnIn) return pixels;
		const sampled = sampleAt(context?.playbackScene ?? playbackScene, shotForFrame, frame).camera;
		const targetId = shotForFrame.optics?.focusTargetId;
		const targetCharacter = (context?.characters ?? characters).find(entry => entry.id === targetId);
		const targetObject = sceneObjects.find(entry => entry.id === targetId);
		const at = targetCharacter ? placementAt(targetCharacter, frame, {
			shotAt: value => shotAtFrame(context?.shots ?? shots, value),
			takeRoot: targetCharacter.id === (context?.activeId ?? activeChar.id) && (context?.motion ?? motion)
				? sampleAt({ frameCount: (context?.motion ?? motion).frames, motion: context?.motion ?? motion }, null, frame).subject : null,
		}) : null;
		const target = at ? { x: at.x, y: 1.3 * bodyScale(targetCharacter), z: at.z }
			: targetObject ? { x: targetObject.x, y: (targetObject.y ?? 0) + (targetObject.height ?? 0) / 2, z: targetObject.z } : null;
		const output = recRef.current?.request.context?.output ?? shotOutput;
		return burnInRgba(pixels, output.width, output.height, reviewSlate({ shot: shotForFrame, frame, fps: TIMELINE_FPS,
			focalMm: sampled?.focalMm, projectName, focusDistance: focusDistance(sampled?.pos, target) }));
	}
	// The greys of a depth video are the shot's own: one pre-pass over its frames counts how much surface stands at each
	// distance (depth-plate.js). These are the two steps of that walk: draw a frame's pass, then the job's own step.
	function depthPrePass(job, startFrame, endFrame, options) {
		return [(frame) => {
			job.controller.signal.throwIfAborted();
			const depth = withExportFrame(frame, () => renderPass(job.capture, job.capture.scene, shotCamRef.current, "depth", null, options));
			if (!depth) throw Object.assign(new Error("Depth capture failed"), { exportFailureCode: "render_failed" });
			return depth;
		}, (frame) => {
			updateExportStatus(job, "preparing", { stage: "depth", completedFrames: frame - startFrame + 1, frameCount: endFrame - startFrame + 1, cancellable: true });
			return exportBoundary(job);
		}];
	}
	async function runShotExport({ startFrame = 0, endFrame, download = true, passKind = null, depthRange = null, depthCurve = "log", fileName = null, decorate = undefined } = {}, job = null) {
		const resolvedEndFrame = endFrame ?? Math.max(0, currentRecordFrameCount() - 1);
		// Preserve the download-free browser seam, without a nested lifecycle.
		if (!job) return executeExportRequest(exportRequest(passKind === "depth" ? "depth_video" : "video",
			(ownedJob) => runShotExport({ startFrame, endFrame: resolvedEndFrame, download, passKind, depthRange, depthCurve, fileName, decorate }, ownedJob),
			{ external: true, download }));
		job.controller.signal.throwIfAborted();
		const output = job.request.context.output;
		// "log" (the default) is the plate made at full precision where the renderer can read it back; the other curves,
		// and "log" where it cannot, are drawn straight into 8 bits.
		const plate = passKind === "depth" && depthCurve === "log" && job.capture.precise ? await surveyedDepthPlate(output, startFrame, resolvedEndFrame, ...depthPrePass(job, startFrame, resolvedEndFrame, PLATE_PASS)) : null;
		if (passKind === "depth" && !plate && !depthRange && resolvedEndFrame > startFrame) depthRange = await depthRangeOverFrames(startFrame, resolvedEndFrame, shotCamRef.current.near, depthCurve, ...depthPrePass(job, startFrame, resolvedEndFrame, { depthCurve }));
		const soften = passKind === "depth" && !plate ? createDepthSoftener(output.width, output.height, DEPTH_SOFTEN_PX * output.height / 1080) : null;
		const result = await exportOffscreenVideo({
			startFrame, endFrame: resolvedEndFrame, fps: TIMELINE_FPS,
			width: output.width, height: output.height,
			capture: (frame, kind) => withExportFrame(frame, !kind ? null : plate ? () => plate.bytes(renderPass(job.capture, job.capture.scene, shotCamRef.current, kind, null, PLATE_PASS))
				: () => renderPass(job.capture, job.capture.scene, shotCamRef.current, kind, null, { depthRange, depthCurve })),
			decorate: passKind ? soften : exportReviewDecoration, ...(decorate !== undefined ? { decorate } : {}),
			passKind, signal: job.controller.signal,
			onFrame: ({ index, frameCount }) => updateExportStatus(job, "encoding", {
				completedFrames: index + 1, frameCount, cancellable: true,
			}),
			onPhase: ({ phase, stage, cancellable }) => updateExportStatus(job, phase, { stage, cancellable }),
		});
		job.controller.signal.throwIfAborted();
		if (download) {
			const slate = (moveSequence?.slate ?? "shot").toLowerCase().replace(/[^a-z0-9]+/g, "-").replace(/^-+|-+$/g, "") || "shot";

			const name = fileName ?? `cozyclay-${slate}.mp4`;
			await saveExport(result.blob, name);
			setRecordedVideoName?.(name);
			setToast((isKo, ko) => ko(`${name} exported · ${result.frameCount} frames`, `${name} 내보냄 · ${result.frameCount}프레임`, `已导出 ${name} · ${result.frameCount} 帧`));
			return { ...result, fileName: name };
		}
		return result;
	}

	function stopShotRecording() {
		const job = recRef.current;
		if (!job?.cancellable) return;
		job.controller.abort();
		updateExportStatus(job, "preparing", { message: ko("Cancelling at the current work boundary…", "현재 작업 경계에서 취소 중…") });
	}

	async function exportDepthVideo(shotId = null) {
		if (recRef.current) return null;
		const atPlayhead = shotIndexAtFrame(shots, tlFrame);
		const target = shotId ? shots.find((entry) => entry.id === shotId) : shots[atPlayhead >= 0 ? atPlayhead : 0] ?? null;
		if (shotId && !target) return null;
		const startFrame = target && (shotId || !motion) ? target.startFrame : 0;
		const endFrame = target && (shotId || !motion) ? target.endFrame : Math.max(0, currentRecordFrameCount() - 1);
		return executeExportRequest(exportRequest("depth_video", async (job) => {
			if (!target) throw Object.assign(new Error("Add a shot before exporting depth video"), { exportFailureCode: "render_failed" });
			return runShotExport({ startFrame, endFrame, passKind: "depth", fileName: "blocking-depth.mp4" }, job);
		}));
	}

	function exportPhaseLabel(phase) {
		return ({ preparing: ko("Preparing", "준비 중"), encoding: ko("Encoding", "인코딩 중"),
			finalizing: ko("Finalizing", "마무리 중"), completed: ko("Completed", "완료"),
			failed: ko("Failed", "실패"), cancelled: ko("Cancelled", "취소됨") })[phase] ?? "";
	}
	return { currentRecordFrameCount, runShotExport, stopShotRecording, exportDepthVideo, exportPhaseLabel };
}
