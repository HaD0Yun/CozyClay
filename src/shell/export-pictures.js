import { startExportAttempt } from "../export-attempt.js";
import { saveExport } from "../export-workspace.js";
import { passFileName, renderPass } from "../render-passes.js";
import { ko } from "../locale.js";
import { trackFeature } from "../analytics.js";
import { depthStill } from "../depth-plate.js";
import { storyboardLine, storyboardCaption, STORYBOARD_FONT } from "./storyboard-caption.js";
import { buildShotPrompt } from "../shot-prompt.js";
import { composeStoryboard } from "../storyboard.js";

export function createPictureExports(inputs) {
	const { embedMode, sceneObjects, setToast, captureRef, shotCamRef, shotOutput, bufferToPng, captureShotFramePng,
		shots, packMetaForShot, tlFps, loadImage } = inputs;
	async function exportRenderPasses() {
		const attempt = startExportAttempt({ export_kind: "render_pass", format: "png", surface: embedMode ? "embed" : "studio", objects: sceneObjects.length });
		let handedOff = 0;
		try {
			const dataUrls = renderPassDataUrls();
			for (const kind of ["depth", "normal"]) { await saveExport(dataUrls[kind], passFileName(kind)); handedOff += 1; }
			setToast(ko("Depth and normal passes exported", "뎁스와 노멀 패스를 내보냈어요"));
			attempt.succeed(); trackFeature("export_render_pass");
		} catch (error) {
			attempt.fail(error, "render_failed", handedOff); setToast(error?.message || String(error));
		}
	}

	// Both passes of the framing the shot camera stands in right now, as PNG
	// data URLs. The rig draws through that same camera for the RGB plate, so
	// the three images register pixel for pixel.
	function renderPassDataUrls(kinds = ["depth", "normal"]) {
		const capture = captureRef.current;
		const cam = shotCamRef.current;
		if (!capture || !cam) throw new Error(ko("The shot renderer is not ready", "샷 렌더러가 아직 준비되지 않았어요"));
		const output = {};
		for (const kind of kinds) {
			const dataUrl = kind === "depth" ? depthStill(capture, cam, shotOutput, bufferToPng) : renderPass(capture, capture.scene, cam, kind, bufferToPng);
			if (!dataUrl) throw new Error(ko("The shot renderer is not ready", "샷 렌더러가 아직 준비되지 않았어요"));
			output[kind] = dataUrl;
		}
		return output;
	}

	// One shot as a picture: its first frame through the offscreen capture rig,
	// as a PNG data URL (null while the renderer has no frame).
	function capturePanelThumbnail(entry) {
		return captureShotFramePng(entry.startFrame);
	}

	/** Contact sheet of the whole cut: one thumbnail and prompt per shot. */
	async function exportStoryboard() {
		const attempt = startExportAttempt({ export_kind: "storyboard", format: "png", surface: embedMode ? "embed" : "studio", objects: sceneObjects.length });
		try {
			if (!shots.length) throw new Error(ko("Add at least one Shot before exporting a storyboard", "스토리보드를 내보내려면 샷을 하나 이상 추가하세요"));
			setToast(ko("Composing the storyboard…", "스토리보드 구성 중…"));
			const cells = [];
			for (const [index, entry] of shots.entries()) {
				const dataUrl = capturePanelThumbnail(entry);
				const meta = packMetaForShot(entry, index);
				cells.push({
					title: storyboardLine(`${index + 1}. ${entry.name}`),
					durationSeconds: Number(((entry.endFrame - entry.startFrame + 1) / tlFps).toFixed(2)),
					// The sheet gives each shot one caption line, and the composer draws
					// it unwrapped: the labelled prompt is folded down to the two lines a
					// board is read for (what the shot is, and on what lens), cut to what
					// fits the cell. The pack's prompt.txt keeps the full block.
					prompt: storyboardCaption(buildShotPrompt(meta, { target: "image" })),
					image: dataUrl ? await loadImage(dataUrl) : null,
				});
			}
			const canvas = composeStoryboard({
				shots: cells,
				columns: Math.min(3, cells.length),
				// 480x300 leaves a 464x164 thumbnail box (16:9 lands at 464x261 before
				// the fit, so the frame is scaled to height) and a caption block wide
				// enough for the 90 characters the composer draws at this size.
				cell: { width: 480, height: 300 },
				createCanvas: storyboardCanvas,
			});
			await saveExport(canvas.toDataURL("image/png"), "cozyclay-storyboard.png");
			setToast(ko(`Storyboard saved · ${cells.length} shots`, `스토리보드 저장됨 · 샷 ${cells.length}개`, `故事板已保存 · ${cells.length} 个镜头`));
			attempt.succeed(); trackFeature("export_storyboard");
		} catch (error) {
			attempt.fail(error); setToast(error?.message || String(error));
		}
	}

	function storyboardCanvas(width, height) {
		const element = document.createElement("canvas");
		element.width = width;
		element.height = height;
		const ctx = element.getContext("2d");
		// The sheet is a deliverable, so it uses the studio's own type
		// stack rather than the canvas default (10px sans-serif).
		ctx.font = STORYBOARD_FONT;
		ctx.textAlign = "left";
		ctx.textBaseline = "top";
		return element;
	}
	return { exportRenderPasses, renderPassDataUrls, exportStoryboard };
}
