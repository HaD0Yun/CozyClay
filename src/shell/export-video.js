import { timelineContentExtent, timelineSpan } from "../timeline-extent.js";
import { shotAtFrame } from "../cuts.js";
import { sampleAt } from "../sample-at.js";
import { placementAt } from "../root-path.js";
import { bodyScale } from "../lowvis/studio/figure.js";
import { burnInRgba, reviewSlate } from "../review-burn-in.js";
import { TIMELINE_FPS } from "../timeline-defaults.js";
import { focusDistance } from "../camera-optics.js";
import { renderPass } from "../render-passes.js";
import { surveyedDepthPlate, PLATE_PASS, depthRangeOverFrames, createDepthSoftener, DEPTH_SOFTEN_PX } from "../depth-plate.js";
import { exportOffscreenVideo } from "../offscreen-export.js";
import { saveExport } from "../export-workspace.js";
import { ko } from "../locale.js";

function exportSlug(text, fallback, maxLength) {
	const raw = String(text ?? "").trim().toLowerCase().replace(/[^\p{L}\p{N}]+/gu, "-").replace(/^-+|-+$/g, "");
	if (!raw) return fallback;
	if (raw.length <= maxLength) return raw;
	const cut = raw.slice(0, maxLength);
	const boundary = cut.lastIndexOf("-");
	return (boundary >= Math.floor(maxLength / 2) ? cut.slice(0, boundary) : cut).replace(/-+$/g, "") || fallback;
}

/** Short MP4 file name: scene alone for the whole film, scene + shot for one shot. */
export function videoExportFileName({ sceneName, shotName = null, shotIndex = null } = {}) {
	const scene = exportSlug(sceneName, "scene", 36);
	if (shotName == null && shotIndex == null) return `cozyclay-${scene}.mp4`;
	const fallback = Number.isInteger(shotIndex) && shotIndex >= 0 ? `shot-${shotIndex + 1}` : "shot";
	return `cozyclay-${scene}-${exportSlug(shotName, fallback, 32)}.mp4`;
}

export function createVideoExports(inputs) {
	const { characters, activeChar, motion, tlFrameCount, recRef, shots, playbackScene, sceneObjects, shotOutput,
		scenes, activeSceneId, projectName, withExportFrame, shotCamRef, updateExportStatus, exportBoundary,
		executeExportRequest, exportRequest, setRecordedVideoName, setToast } = inputs;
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

	// Both passes use the same inclusive range. Only a requested shot trims it and names the shot.
	function videoRange(shot = null) {
		if (shot) {
			const index = shots.findIndex((entry) => entry.id === shot.id);
			return { startFrame: shot.startFrame, endFrame: shot.endFrame, shotName: shot.name, shotIndex: index >= 0 ? index : 0 };
		}
		return { startFrame: 0, endFrame: Math.max(0, timelineSpan(currentRecordFrameCount(), shots) - 1) };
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
	// Survey the requested range once so every cut uses the same depth scale.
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
	async function runShotExport({ startFrame = 0, endFrame, download = true, passKind = null, depthRange = null, depthCurve = "log", fileName = null, decorate = undefined, shotName = null, shotIndex = null } = {}, job = null) {
		const resolvedEndFrame = endFrame ?? Math.max(0, currentRecordFrameCount() - 1);
		// Preserve the download-free browser seam, without a nested lifecycle.
		if (!job) return executeExportRequest(exportRequest(passKind === "depth" ? "depth_video" : "video",
			(ownedJob) => runShotExport({ startFrame, endFrame: resolvedEndFrame, download, passKind, depthRange, depthCurve, fileName, decorate, shotName, shotIndex }, ownedJob),
			{ external: true, download }));
		job.controller.signal.throwIfAborted();
		const output = job.request.context.output;
		// "log" (the default) is the plate made at full precision where the renderer can read it back; the other curves,
		// and "log" where it cannot, are drawn straight into 8 bits.
		const plate = passKind === "depth" && depthCurve === "log" && job.capture.precise ? await surveyedDepthPlate(output, startFrame, resolvedEndFrame, ...depthPrePass(job, startFrame, resolvedEndFrame, PLATE_PASS)) : null;
		if (passKind === "depth" && !plate && !depthRange) {
			depthRange = await depthRangeOverFrames(startFrame, resolvedEndFrame, shotCamRef.current, depthCurve,
				...depthPrePass(job, startFrame, resolvedEndFrame, { depthCurve }));
		}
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
			const sceneName = scenes?.find((entry) => entry.id === activeSceneId)?.name || projectName;
			const name = fileName ?? videoExportFileName({ sceneName, shotName, shotIndex });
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
		const target = shotId ? shots.find((entry) => entry.id === shotId) : null;
		if (shotId && !target) return null;
		const range = videoRange(target);
		return executeExportRequest(exportRequest("depth_video", async (job) => {
			if (!shots.length) throw Object.assign(new Error("Add a shot before exporting depth video"), { exportFailureCode: "render_failed" });
			return runShotExport({ ...range, passKind: "depth", fileName: "blocking-depth.mp4" }, job);
		}));
	}

	function exportPhaseLabel(phase) {
		return ({ preparing: ko("Preparing", "준비 중"), encoding: ko("Encoding", "인코딩 중"),
			finalizing: ko("Finalizing", "마무리 중"), completed: ko("Completed", "완료"),
			failed: ko("Failed", "실패"), cancelled: ko("Cancelled", "취소됨") })[phase] ?? "";
	}
	return { currentRecordFrameCount, videoRange, runShotExport, stopShotRecording, exportDepthVideo, exportPhaseLabel };
}
