import { useRef, useState, useEffect } from "react";
import { WORKSPACE_LAYOUT_KEY } from "../stage-startup-defaults.js";

export const MIN_STAGE_WIDTH = 440;

export function clampSidePanelWidth({ kind, proposed, leftWidth = 0, sidebarWidth = 0, windowWidth, leftCollapsed = false, gap = 3 }) {
	const reserved = MIN_STAGE_WIDTH + gap * 4;
	if (kind === "left") {
		const max = Math.max(140, Math.min(windowWidth * 0.35, windowWidth - sidebarWidth - reserved));
		return Math.round(Math.max(140, Math.min(max, proposed)));
	}
	const other = leftCollapsed ? 0 : leftWidth;
	const max = Math.max(180, Math.min(windowWidth * 0.5, windowWidth - other - reserved));
	return Math.round(Math.max(180, Math.min(max, proposed)));
}

export function useWorkspace({ workspaceLayout, setWorkspaceLayout, shotOutput, runStudioAction }) {
	const stageRef = useRef();
	const mainPaneRef = useRef();
	const insetPaneRef = useRef();
	// The shot preview pane: the recording camera's framed output, rendered
	// like an exported frame (no editing chrome) while the editor camera owns
	// the main pane.
	const shotPreviewRef = useRef();
	// User-dragged inset position (px, stage-relative). null = the CSS default
	// (top-right); double-clicking the tag snaps back to it.
	const [insetPos, setInsetPos] = useState(null);
	// Timestamp of the last fold toggle that came from the tag strip (click or
	// caret). A double-click started on the tag lands its dblclick event on
	// the pane body afterwards — the body listener skips those, or every tag
	// double-click would toggle twice.
	const insetToggledAtRef = useRef(0);
	const planCamRef = useRef();
	const planHostRef = insetPaneRef;

	useEffect(() => {
		// The landing-page playground runs a fixed, throwaway layout: whatever a
		// visitor drags in the iframe must never overwrite the layout they use in
		// the real studio (same origin, same key).
		// Quota-guarded like persistScenes: a full disk used to throw out of
		// this effect and blank the studio mid-resize (issue #63).
		try {
			localStorage.setItem(WORKSPACE_LAYOUT_KEY, JSON.stringify(workspaceLayout));
		} catch (err) {
			console.warn("[cozyclay] workspace layout not saved:", err?.name ?? err);
		}
	}, [workspaceLayout]);

	// The Top-View's wheel zoom and pan live with the board (plan-navigation.js).
	// The wheel's zoom is kept here with the workspace layout; a framing the
	// view chose itself (an opening, Home) is only shown in the tag.
	const [planZoomFit, setPlanZoomFit] = useState(null);
	const setPlanZoom = (planZoom, kept) => { setPlanZoomFit(kept ? null : planZoom); if (kept) setWorkspaceLayout((current) => (current.planZoom === planZoom ? current : { ...current, planZoom })); };
	const planZoomShown = planZoomFit ?? workspaceLayout.planZoom;

	const [preferencesOpen, setPreferencesOpen] = useState(false);
	const [flySpeed, setFlySpeed] = useState(1);
	const workspaceStyle = {
		"--shell-right-width": workspaceLayout.shellSidebarWidth && `${workspaceLayout.shellSidebarWidth}px`,
		"--shell-outliner-height": workspaceLayout.shellOutlinerHeight && `${workspaceLayout.shellOutlinerHeight}px`,
		"--shell-dock-height": workspaceLayout.shellDockHeight && `${workspaceLayout.shellDockHeight}px`,
		"--shell-left-width": workspaceLayout.shellLeftWidth && `${workspaceLayout.shellLeftWidth}px`,
		"--shell-camera-width": workspaceLayout.shellCameraWidth && `${workspaceLayout.shellCameraWidth}px`,
		"--shot-aspect": shotOutput.aspect,
		"--hierarchy-width": `${workspaceLayout.hierarchyWidth}px`,
		"--sidebar-width": `${workspaceLayout.sidebarWidth}px`,
		"--timeline-height": `${workspaceLayout.timelineHeight}px`,
		"--inset-width": `${workspaceLayout.insetWidth}px`,
		"--inset-height": `${workspaceLayout.insetHeight}px`,
	};

	function beginWorkspaceResize(kind, e) {
		if (e.button !== 0) return;
		e.preventDefault();
		e.stopPropagation();
		const target = e.currentTarget;
		const pointerId = e.pointerId;
		try { target.setPointerCapture?.(pointerId); } catch { /* pointer capture optional */ }
		const startX = e.clientX;
		const startY = e.clientY;
		const shell = target.closest(".app");
		const sidebarWidth = shell.querySelector(".studio-right-column").getBoundingClientRect().width;
		const leftWidth = shell.querySelector(".studio-left-column")?.getBoundingClientRect().width ?? 0;
		const hierarchyHeight = shell.querySelector(".hierarchy-left")?.getBoundingClientRect().height ?? 0;
		const mainHeight = shell.querySelector(".workspace").getBoundingClientRect().height;
		const dockHeight = shell.querySelector(".bottom-window").getBoundingClientRect().height;
		const cameraWidth = Number.parseFloat(getComputedStyle(shell).getPropertyValue("--shell-camera-width")) || 340;
		const leftCollapsed = shell.hasAttribute("data-left-collapsed");
		const gap = Number.parseFloat(getComputedStyle(shell).getPropertyValue("--shell-gap")) || 3;
		const onMove = (ev) => {
			const dx = ev.clientX - startX;
			const dy = ev.clientY - startY;
			setWorkspaceLayout((current) => {
				if (kind === "left") {
					return { ...current, shellLeftWidth: clampSidePanelWidth({ kind, proposed: leftWidth + dx, sidebarWidth, windowWidth: window.innerWidth, gap }) };
				}
				if (kind === "camera") {
					return { ...current, shellCameraWidth: Math.round(Math.max(220, Math.min(560, cameraWidth - dx))) };
				}
				if (kind === "sidebar") {
					return {
						...current,
						shellSidebarWidth: clampSidePanelWidth({ kind, proposed: sidebarWidth - dx, leftWidth, windowWidth: window.innerWidth, leftCollapsed, gap }),
					};
				}
				if (kind === "hierarchy") {
					return {
						...current,
						shellOutlinerHeight: Math.round(Math.max(120, Math.min(mainHeight - 120, hierarchyHeight + dy))),
					};
				}
				return {
					...current,
					shellDockHeight: Math.round(Math.max(110, Math.min(window.innerHeight * 0.58, dockHeight - dy))),
				};
			});
		};
		const onUp = () => {
			try { target.releasePointerCapture?.(pointerId); } catch { /* already released */ }
			document.body.classList.remove("is-resizing", `resize-${kind}`);
			window.removeEventListener("pointermove", onMove);
			window.removeEventListener("pointerup", onUp);
			window.removeEventListener("pointercancel", onUp);
		};
		document.body.classList.add("is-resizing", `resize-${kind}`);
		window.addEventListener("pointermove", onMove);
		window.addEventListener("pointerup", onUp);
		window.addEventListener("pointercancel", onUp);
	}

	// Double-clicking the inset body folds it (like a window titlebar). The
	// tag keeps its own double-click (snap back to the corner); the old
	// Scene↔Top-View big-pane swap on double-click is gone — the Top-View is
	// always the inset, folded or not. Pane divs are pointer-events:none off
	// the plan board, so this hit-tests the rect instead of DOM targeting.
	useEffect(() => {
		const onDblClick = (event) => {
			const pane = insetPaneRef.current;
			if (!pane) return;
			if (event.target.closest?.(".vp-inset-tag")) return; // the tag's own gesture
			if (Date.now() - insetToggledAtRef.current < 450) return; // a tag gesture already folded this double-click
			const rect = pane.getBoundingClientRect();
			if (event.clientX < rect.left || event.clientX > rect.right || event.clientY < rect.top || event.clientY > rect.bottom) return;
			setWorkspaceLayout((current) => ({ ...current, insetCollapsed: !current.insetCollapsed }));
		};
		window.addEventListener("dblclick", onDblClick);
		return () => window.removeEventListener("dblclick", onDblClick);
	}, [setWorkspaceLayout]);

	// Drag the inset pane by its tag chip. Window-level listeners so a fast
	// drag off the chip keeps moving the pane; bounds clamp to the stage.
	function beginInsetDrag(e) {
		if (e.button !== 0) return;
		const stage = stageRef.current;
		const pane = insetPaneRef.current;
		if (!stage || !pane) return;
		e.preventDefault();
		e.stopPropagation();
		const stageRect = stage.getBoundingClientRect();
		const paneRect = pane.getBoundingClientRect();
		const grabX = e.clientX - paneRect.left;
		const grabY = e.clientY - paneRect.top;
		// Dragging the collapsed pill clamps against the EXPANDED size, so a
		// pill parked at an edge can never expand out from under the sidebar.
		const effW = workspaceLayout.insetCollapsed ? workspaceLayout.insetWidth : paneRect.width;
		const effH = workspaceLayout.insetCollapsed ? workspaceLayout.insetHeight : paneRect.height;
		// Foldout semantics on the tag strip: a click without movement folds,
		// a drag past the threshold moves the pane — same gesture family as the
		// inspector's foldout headers.
		let moved = false;
		const onMove = (ev) => {
			if (!moved && Math.abs(ev.clientX - e.clientX) < 4 && Math.abs(ev.clientY - e.clientY) < 4) return;
			moved = true;
			setInsetPos({
				x: Math.max(8, Math.min(ev.clientX - stageRect.left - grabX, stageRect.width - effW - 8)),
				y: Math.max(8, Math.min(ev.clientY - stageRect.top - grabY, stageRect.height - effH - 8)),
			});
		};
		const onUp = (ev) => {
			window.removeEventListener("pointermove", onMove);
			window.removeEventListener("pointerup", onUp);
			window.removeEventListener("pointercancel", onUp);
			// A double-click is one deliberate fold, not two: the second click's
			// pointerup carries detail=2 and is ignored, so rapid clicking never
			// flicker-toggles the inset.
			if (!moved && ev.detail <= 1) {
				insetToggledAtRef.current = Date.now();
				runStudioAction("view.setInset", { collapsed: !workspaceLayout.insetCollapsed });
			}
		};
		window.addEventListener("pointermove", onMove);
		window.addEventListener("pointerup", onUp);
		window.addEventListener("pointercancel", onUp);
	}

	// Expanding reclamps the parked position against the restored size: a
	// pill dragged to the stage edge must expand INTO the stage, not under
	// the inspector sidebar.
	function expandInset() {
		const stage = stageRef.current;
		if (stage) {
			const stageRect = stage.getBoundingClientRect();
			const maxX = Math.max(8, stageRect.width - workspaceLayout.insetWidth - 8);
			const maxY = Math.max(8, stageRect.height - workspaceLayout.insetHeight - 8);
			setInsetPos((pos) => (pos ? { x: Math.min(pos.x, maxX), y: Math.min(pos.y, maxY) } : pos));
		}
		setWorkspaceLayout((current) => ({ ...current, insetCollapsed: false }));
	}
	/** Fold or unfold the Top-View inset: the Top button, the inset's own
	 * toggle, its tag click and run_action view.setInset. */
	function setInsetCollapsed(collapsed) {
		if (collapsed) setWorkspaceLayout((current) => ({ ...current, insetCollapsed: true }));
		else expandInset();
	}

	function beginInsetResize(e) {
		if (e.button !== 0) return;
		const stage = stageRef.current;
		const pane = insetPaneRef.current;
		if (!stage || !pane) return;
		e.preventDefault();
		e.stopPropagation();
		const stageRect = stage.getBoundingClientRect();
		const paneRect = pane.getBoundingClientRect();
		const startX = e.clientX;
		const startY = e.clientY;
		const originX = paneRect.left - stageRect.left;
		const originY = paneRect.top - stageRect.top;
		if (!insetPos) setInsetPos({ x: originX, y: originY });
		const onMove = (ev) => {
			const width = Math.max(190, Math.min(stageRect.width - originX - 8, paneRect.width + ev.clientX - startX));
			const height = Math.max(150, Math.min(stageRect.height - originY - 8, paneRect.height + ev.clientY - startY));
			setWorkspaceLayout((current) => ({ ...current, insetWidth: width, insetHeight: height }));
		};
		const onUp = () => {
			document.body.classList.remove("is-resizing", "resize-inset");
			window.removeEventListener("pointermove", onMove);
			window.removeEventListener("pointerup", onUp);
			window.removeEventListener("pointercancel", onUp);
		};
		document.body.classList.add("is-resizing", "resize-inset");
		window.addEventListener("pointermove", onMove);
		window.addEventListener("pointerup", onUp);
		window.addEventListener("pointercancel", onUp);
	}
	return { stageRef, mainPaneRef, insetPaneRef, shotPreviewRef, insetPos, insetToggledAtRef, planCamRef, planHostRef,
		setPlanZoom, planZoomShown, preferencesOpen, setPreferencesOpen, flySpeed, setFlySpeed, workspaceStyle,
		beginWorkspaceResize, beginInsetDrag, expandInset, setInsetCollapsed, beginInsetResize };
}
