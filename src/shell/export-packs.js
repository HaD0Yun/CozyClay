import { ko } from "../locale.js";
import { startExportAttempt } from "../export-attempt.js";
import { serializeOtio } from "../otio.js";
import { saveExport } from "../export-workspace.js";
import { exportFailureCode } from "../analytics.js";
import { sampleAt } from "../sample-at.js";
import { fovToFocalMm } from "../shot.js";
import { shotCaptureMeta } from "../shot-meta.js";
import { keyframePackEntries, keyframePackName } from "../keyframe-pack.js";
import { buildShotPrompt } from "../shot-prompt.js";
import { buildZip } from "../zip-store.js";
import { shotIndexAtFrame } from "../cuts.js";

export function createPackExports(inputs) {
	const { shots, setToast, sceneObjects, scenes, activeSceneId, playbackScene, activeChar, characters,
		motion, withExportFrame, bufferToPng, recRef, keyLight, tlFps, shotAspectKey, shotOutput, shot, fovDeg, filmback,
		executeExportRequest, exportRequest, updateExportStatus, exportBoundary, runShotExport, tlFrame } = inputs;
	async function downloadOtioCutList() {
		if (!shots.length) {
			setToast(ko("Add at least one Shot before exporting OTIO", "OTIO를 내보내려면 샷을 하나 이상 추가하세요"));
			return;
		}
		const attempt = startExportAttempt({ export_kind: "otio", format: "otio", surface: "studio", objects: sceneObjects.length });
		try {
			const activeScene = scenes.find((entry) => entry.id === activeSceneId);
			const exportScene = {
				...playbackScene,
				name: activeScene?.name,
				activeCharacterId: activeChar.id,
				characters: characters.map((entry) => entry.id === activeChar.id ? { ...entry, sessionMotion: motion } : { ...entry }),
				objects: sceneObjects,
			};
			const text = serializeOtio(exportScene, shots);
			const blob = new Blob([text], { type: "application/json" });
			const slug = (activeScene?.name ?? "cut-list").toLowerCase().replace(/[^a-z0-9]+/g, "-").replace(/^-+|-+$/g, "") || "cut-list";
			await saveExport(blob, `cozyclay-${slug}.otio`); attempt.succeed();
			const frameCount = shots.reduce((sum, entry) => sum + (entry.endFrame - entry.startFrame + 1), 0);
			setToast(ko(`OTIO saved · ${shots.length} shots · ${frameCount} frames`, `OTIO 저장됨 · 샷 ${shots.length}개 · ${frameCount}프레임`, `OTIO 已保存 · ${shots.length} 个镜头 · ${frameCount} 帧`));
		} catch (error) {
			attempt.fail(error); setToast(error?.message || String(error));
		}
	}

	/* ======================= reference-pack exports (#165) =================
	 * Three deliverables a video model actually asks for, all built from the
	 * SAME offscreen capture rig the MP4 export uses, so what ships matches
	 * what the editor previewed:
	 *   - a per-shot keyframe pack (first/last frame, clip, camera, prompt),
	 *   - depth + normal conditioning passes of the current framing,
	 *   - a storyboard contact sheet of the whole cut.
	 */

	function loadImage(dataUrl) {
		return new Promise((resolve, reject) => {
			const image = new Image();
			image.onload = () => resolve(image);
			image.onerror = () => reject(new Error("A captured frame could not be decoded"));
			image.src = dataUrl;
		});
	}

	function dataUrlToBytes(dataUrl) {
		const binary = atob(dataUrl.slice(dataUrl.indexOf(",") + 1));
		const bytes = new Uint8Array(binary.length);
		for (let index = 0; index < binary.length; index += 1) bytes[index] = binary.charCodeAt(index);
		return bytes;
	}

	// One frame of the shot as the recorder would draw it: applyExportFrame
	// poses every cast member and parks the shot camera for that absolute
	// frame, exactly as the MP4 pass does. Bones and camera are put back
	// afterwards, so a pack built mid-session leaves the viewport untouched.
	function captureShotFramePng(frame) {
		const buffer = withExportFrame(frame);
		try { return buffer ? bufferToPng(buffer) : null; }
		catch (error) {
			throw Object.assign(new Error(error?.message || String(error), { cause: error }), { exportFailureCode: exportFailureCode(error, "render_failed") });
		}
	}

	// The framing the shot camera stands in at a frame, in the same shape the
	// camera keys use — camera.json carries it so a tool can rebuild the pull.
	function shotFramingAtFrame(entry, frame) {
		const context = recRef.current?.request.context;
		const sampled = sampleAt(context?.playbackScene ?? playbackScene, entry, frame).camera ?? context?.framing;
		if (!sampled) return null;
		return { pos: { x: sampled.pos.x, y: sampled.pos.y, z: sampled.pos.z }, yaw: sampled.yaw, pitch: sampled.pitch, fovDeg: sampled.fovDeg };
	}

	function packMetaForShot(entry, shotIndex) {
		const context = recRef.current?.request.context;
		const sampled = sampleAt(context?.playbackScene ?? playbackScene, entry, entry.startFrame).camera;
		const renderedFov = Number.isFinite(sampled?.fovDeg) ? sampled.fovDeg : fovDeg;
		const renderedFocal = Number.isFinite(sampled?.focalMm)
			? sampled.focalMm
			: Number.isFinite(renderedFov)
				? fovToFocalMm((renderedFov * Math.PI) / 180, filmback?.sensorId, filmback?.aspectRatio)
				: shot?.focalMm;
		return shotCaptureMeta({
			shot: entry,
			shotIndex,
			stage: { keyLight },
			cast: characters,
			fps: tlFps,
			aspectKey: shotAspectKey,
			size: { width: shotOutput.width, height: shotOutput.height },
			frame: entry.startFrame,
			// Use the lens the shot camera actually renders with at its start frame.
			lens: { focalMm: renderedFocal, fovDeg: renderedFov },
		});
	}

	// Build one shot's pack: both endpoint frames, the clip between them, the
	// camera state and the prompt. Returns the archive bytes plus the entry
	// names, so the download path, the embed message and QA all share it.
	async function buildShotKeyframePack(entry, index, onProgress = null, job = null) {
		// Embed/Workflow and the public QA API already own their lifecycle. The
		// shared lock still covers their endpoint captures and archive stages.
		if (!job) {
			const snapshot = structuredClone(entry);
			return executeExportRequest(exportRequest("keyframe_pack",
				(ownedJob) => buildShotKeyframePack(snapshot, index, onProgress, ownedJob), { external: true, download: false }));
		}
		updateExportStatus(job, "preparing", { stage: "frames", cancellable: true });
		await exportBoundary(job);
		const packShot = { title: entry.name, index: index + 1, startFrame: entry.startFrame, endFrame: entry.endFrame };
		onProgress?.(ko(`Rendering frames for "${entry.name}"`, `"${entry.name}" 프레임 렌더링 중`, `正在渲染“${entry.name}”的帧`));
		const firstUrl = captureShotFramePng(entry.startFrame);
		if (!firstUrl) throw Object.assign(new Error(ko("The shot renderer is not ready", "샷 렌더러가 아직 준비되지 않았어요")), { exportFailureCode: "render_failed" });
		await exportBoundary(job);
		const lastUrl = entry.endFrame > entry.startFrame ? captureShotFramePng(entry.endFrame) : null;
		await exportBoundary(job);
		onProgress?.(ko(`Recording the clip for "${entry.name}"`, `"${entry.name}" 클립 녹화 중`, `正在录制“${entry.name}”的片段`));
		const recorded = await runShotExport({ startFrame: entry.startFrame, endFrame: entry.endFrame, download: false }, job);
		updateExportStatus(job, "finalizing", { stage: "archive", cancellable: true });
		await exportBoundary(job);
		const clipBytes = new Uint8Array(await recorded.blob.arrayBuffer());
		job.controller.signal.throwIfAborted();
		const meta = packMetaForShot(entry, index);
		const entries = keyframePackEntries({
			shot: packShot,
			fps: tlFps,
			firstFramePng: dataUrlToBytes(firstUrl),
			lastFramePng: lastUrl ? dataUrlToBytes(lastUrl) : null,
			clip: { data: clipBytes, ext: recorded.mimeType === "video/webm" ? "webm" : "mp4" },
			camera: {
				...meta,
				framing: {
					start: shotFramingAtFrame(entry, entry.startFrame),
					end: shotFramingAtFrame(entry, entry.endFrame),
				},
			},
			prompt: buildShotPrompt(meta, { target: "video" }),
		});
		const bytes = buildZip(entries);
		// ZIP construction is synchronous: cancellation takes effect after that
		// work unit, before any file is handed off or the next shot is started.
		await exportBoundary(job);
		return { name: keyframePackName(packShot), entries, bytes };
	}

	// The shot a pack is built for: an explicit id, else the one under the
	// playhead, else the first authored shot.
	function shotIndexForPack(shotId = null) {
		if (shotId) {
			const index = shots.findIndex((entry) => entry.id === shotId);
			if (index < 0) throw new Error(`Unknown shots ID: ${shotId}`);
			return index;
		}
		if (!shots.length) throw new Error(ko("Add at least one Shot before exporting a keyframe pack", "키프레임 팩을 내보내려면 샷을 하나 이상 추가하세요"));
		const atPlayhead = shotIndexAtFrame(shots, tlFrame);
		return atPlayhead >= 0 ? atPlayhead : 0;
	}

	/** Download the keyframe pack for one shot, or (Shift) for every shot. */
	async function exportKeyframePacks(everyShot = false, shotId = null) {
		if (recRef.current) return null;
		const atPlayhead = shotIndexAtFrame(shots, tlFrame);
		const current = shotId ? shots.findIndex((entry) => entry.id === shotId) : atPlayhead >= 0 ? atPlayhead : 0;
		if (shotId && current < 0) return null;
		const targets = everyShot ? shots.map((_, index) => index) : [current];
		return executeExportRequest(exportRequest("keyframe_pack", async (job) => {
			if (!job.request.context.shots.length) throw new Error(ko("Add at least one Shot before exporting a keyframe pack", "키프레임 팩을 내보내려면 샷을 하나 이상 추가하세요"));
			for (const [order, index] of targets.entries()) {
				if (job.request.handedOff.has(index)) continue;
				job.label = ko(`Shot ${order + 1} of ${targets.length}`, `샷 ${order + 1} / ${targets.length}`, `第 ${order + 1} 个镜头，共 ${targets.length} 个`);
				const pack = await buildShotKeyframePack(job.request.context.shots[index], index, null, job);
				job.controller.signal.throwIfAborted();
				await saveExport(new Blob([pack.bytes], { type: "application/zip" }), pack.name);
				job.request.handedOff.add(index);
				setToast(ko(`${pack.name} exported · ${pack.entries.length} files`, `${pack.name} 내보냄 · 파일 ${pack.entries.length}개`, `已导出 ${pack.name} · ${pack.entries.length} 个文件`));
				await exportBoundary(job);
			}
		}));
	}
	return { downloadOtioCutList, loadImage, captureShotFramePng, shotFramingAtFrame, packMetaForShot, buildShotKeyframePack,
		shotIndexForPack, exportKeyframePacks };
}
