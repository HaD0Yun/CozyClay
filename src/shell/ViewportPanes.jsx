import { guideGeometry } from "../shot-guides.js";
import { slateLineKo } from "../stage-labels-ko.js";
import { ko } from "../locale.js";
import ToolLabel from "../scene-node/ToolLabel.jsx";
import { planZoomLabel } from "../plan-navigation.js";

/**
 * Composition guides stretched over whichever DOM rect currently shows the
 * shot frame. The SVG uses a 0..100 space with preserveAspectRatio="none":
 * proportional guides (thirds, golden, safe) stay correct under any aspect,
 * and non-scaling strokes keep the ink one pixel wide. Overlay only — it
 * never reaches the WebGL scene or exported pixels.
 */
function ShotGuideOverlay({ mode, aspect, className = "" }) {
	const geometry = guideGeometry(mode);
	if (geometry.lines.length === 0 && geometry.rects.length === 0) return null;
	// The viewBox carries the shot aspect and "meet" centers it, so the SVG
	// letterboxes itself exactly like the framed render underneath — the same
	// fit rule, computed by the same engine, with no JS measurement.
	const spanX = 100 * (aspect || 1);
	const sx = (value) => (value / 100) * spanX;
	return (
		<div className={"shot-guides " + className} aria-hidden="true" data-guide-mode={mode}>
			<svg viewBox={`0 0 ${spanX} 100`} preserveAspectRatio="xMidYMid meet">
				{geometry.lines.map((l, index) => (
					<line key={index} x1={sx(l.x1)} y1={l.y1} x2={sx(l.x2)} y2={l.y2} vectorEffect="non-scaling-stroke" />
				))}
				{geometry.rects.map((r) => (
					<rect key={r.kind} x={sx(r.x)} y={r.y} width={sx(r.width)} height={r.height} className={"guide-" + r.kind} vectorEffect="non-scaling-stroke" />
				))}
			</svg>
		</div>
	);
}

export function ViewportPanes(props) {
	const { mainPaneRef, subjectVisible, playMode, lookThroughShot, shot, insetPaneRef, ikMode, workspaceLayout,
		shotOutput, insetPos, beginInsetDrag, insetToggledAtRef, runStudioAction, planZoomShown, beginInsetResize,
		shotPreviewRef, guideMode, enterShotLook, exitPreview } = props;
	return <>
		<div ref={mainPaneRef} className="vp-pane vp-main">
			<div className={"caption" + (subjectVisible ? "" : " off")} hidden={playMode || !lookThroughShot}>
				{subjectVisible ? slateLineKo(shot) : ko("CHARACTER OUT OF FRAME", "인물이 프레임 밖에 있어요", "角色不在画面内")}
			</div>
		</div>
		<div
			ref={insetPaneRef}
			hidden={playMode}
			className={"vp-pane vp-inset" + (ikMode ? " shot" : " plan") + (workspaceLayout.insetCollapsed ? " collapsed" : "")}
			style={{
				"--shot-aspect": shotOutput.aspect,
				...(insetPos ? { left: insetPos.x, top: insetPos.y, right: "auto" } : {}),
			}}
		>
			<span
				className="vp-inset-tag"
				title={workspaceLayout.insetCollapsed ? ko("Click or ▸ to expand · drag to move", "클릭 또는 ▸로 펼치기 · 드래그로 이동") : ikMode ? ko("Click or ▾ to fold · drag to move", "클릭 또는 ▾로 접기 · 드래그로 이동") : ko("Click or ▾ to fold · drag to move · in the view: middle-, right- or Alt-drag pans, wheel zooms, Home shows everything", "클릭 또는 ▾로 접기 · 드래그로 이동 · 뷰 안에서: 가운데·오른쪽·Alt 드래그로 이동, 휠로 확대·축소, Home으로 전체 보기")}
				onPointerDown={beginInsetDrag}
			>
				<span
					className="vp-inset-caret"
					role="button"
					tabIndex={-1}
					aria-expanded={!workspaceLayout.insetCollapsed}
					aria-label={workspaceLayout.insetCollapsed ? ko("Expand inset view", "인셋 보기 펼치기") : ko("Collapse inset view", "인셋 보기 접기")}
					title={workspaceLayout.insetCollapsed ? ko("Expand inset view", "인셋 보기 펼치기") : ko("Collapse inset view", "인셋 보기 접기")}
					onPointerDown={(e) => e.stopPropagation()}
					// Same one-fold-per-gesture rule as the tag: ignore the
					// second click of a double-click (detail=2).
					onClick={(e) => {
						if (e.detail > 1) return;
						insetToggledAtRef.current = Date.now();
						runStudioAction("view.setInset", { collapsed: !workspaceLayout.insetCollapsed });
					}}
				>
					<ToolLabel icon={workspaceLayout.insetCollapsed ? "chevron" : "fold"} />
				</span>
				{ikMode ? ko("Shot view", "샷 뷰") : ko("Top-View", "탑뷰")}
				{!ikMode && planZoomShown !== 1 && !workspaceLayout.insetCollapsed && (
					<em className="vp-inset-zoom">{planZoomLabel(planZoomShown)}×</em>
				)}
			</span>
			{!workspaceLayout.insetCollapsed && (
				<span
					className="vp-inset-resize"
					role="separator"
				aria-label={ko("Resize inset view", "인셋 보기 크기 조절")}
					onPointerDown={beginInsetResize}
				/>
			)}
		</div>

		<div
			ref={shotPreviewRef}
			className="vp-pane vp-shot-preview"
			style={{ "--shot-aspect": shotOutput.aspect }}
		>
			<ShotGuideOverlay mode={guideMode} aspect={shotOutput.aspect} />
			<span className="vp-inset-tag vp-shot-preview-tag">
				<span className="vp-rec-dot" aria-hidden="true" />
				{ko("Shot", "샷")}
				<button
					type="button"
					className="vp-look-through"
					aria-label={ko("Look through the shot camera", "샷 카메라 시점으로 보기")}
					title={ko("Look through the shot camera — right-drag, WASD and orbit set the recording lens (Esc returns)", "샷 카메라 시점으로 보기 — 오른쪽 드래그, WASD, 궤도 회전으로 녹화 렌즈를 맞춰요 (Esc로 돌아오기)")}
					onClick={enterShotLook}
				>
					<svg width="11" height="11" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.4" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
						<path d="M15 3h6v6" />
						<path d="M21 3l-8 8" />
						<path d="M9 21H3v-6" />
						<path d="M3 21l8-8" />
					</svg>
					{ko("Look through", "시점 보기")}
				</button>
			</span>
		</div>
		{/* The player's only visible affordance: without it Esc would be
		    the sole way back, and the embed has no way back at all — the
		    Workflow node's preview is meant to stay in the shot view. */}
		{lookThroughShot && !ikMode && (
			<button
				type="button"
				className="vp-inset-tag vp-look-through-exit"
				title={ko("Return to the editor view (Esc)", "에디터 시점으로 돌아가기 (Esc)")}
				onClick={exitPreview}
			>
				<span className="vp-rec-dot" aria-hidden="true" />
				{ko("Shot camera", "샷 카메라")}
				<span className="vp-exit-hint">{ko("Esc · exit", "Esc · 나가기")}</span>
			</button>
		)}

		{/* Composition guides are an opt-in viewer preference (default off),
		    so they follow the shot camera into the player rather than being
		    counted as chrome. */}
		{lookThroughShot && !ikMode && (
			<ShotGuideOverlay mode={guideMode} aspect={shotOutput.aspect} className="lookthrough" />
		)}
		<div className="film-frame" hidden={playMode || !lookThroughShot}>
			<span />
			<span />
			<span />
			<span />
		</div>
	</>;
}
