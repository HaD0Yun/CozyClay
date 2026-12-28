import { useEffect } from "react";
import { toggleViewportTool, viewportTools } from "../viewport-tools.js";
import { GIZMO_HOTKEYS } from "../stage-startup-defaults.js";
import { playbackFrame } from "../motion/playback-frame-store.js";
import { installWheelNumber } from "../wheel-number.js";

const modes = { Digit1: "scene", Digit2: "pose", Digit3: "camera" };

export function useInput(editor) {
	useEffect(() => {
		// A rail knob consumes pointerup in capture. Observe it there, but let
		// the control apply the last delta before committing the gesture.
		let release;
		function settle() {
			if (!release) return;
			clearTimeout(release.timer);
			const { cancel } = release;
			release = null;
			editor.finishPointer(cancel);
		}
		function start() {
			settle();
			editor.startPointer();
		}
		function end(event) {
			clearTimeout(release?.timer);
			release = { cancel: event.type !== "pointerup", timer: setTimeout(settle, 0) };
		}
		// Undo belongs to a field only while it holds text that is typed and not yet committed (Enter or leaving commits).
		let typing = null;
		const typed = event => { typing = event.target.closest("textarea, [contenteditable=true], input:not([type=range], [type=checkbox], [type=color])"); };
		const left = () => { typing = null; };
		const entered = event => { if (event.key === "Enter" && !event.isComposing && event.target?.tagName === "INPUT") typing = null; }; // in capture: some fields keep Enter to themselves
		function keydown(event) {
			settle();
			const field = event.target?.closest?.("input, textarea, select, [contenteditable=true]");
			const undoes = (event.ctrlKey || event.metaKey) && ["KeyZ", "KeyY"].includes(event.code);
			if (event.defaultPrevented || event.isComposing || field && (!undoes || field === typing)) return;
			const view = editor.view;
			if (view.flyingRef.current || document.querySelector("dialog[open], [role=dialog][aria-modal=true], [role=menu]")) return;
			const mod = event.ctrlKey || event.metaKey;
			field?.blur(); // it shows the value of before the undo until it is left
			if (mod && event.code === "KeyZ") {
				if (event.shiftKey) editor.redoScene();
				else if (!view.cancelPendingIkEdit()) editor.undoScene("key");
			} else if (mod && event.code === "KeyY") editor.redoScene();
			else if (mod && event.code === "KeyD" && view.selectedSceneObject) editor.perform("object.duplicate");
			else if (mod || event.altKey) return;
			else if (modes[event.code]) {
				if (event.repeat) return;
				const mode = modes[event.code];
				if (mode === "camera" && !view.lookThroughShot) view.enterShotLook();
				else if (view.workflowMode !== mode) view.selectWorkflowMode(mode);
				else if (mode === "scene" && view.lookThroughShot) view.exitPreview();
			} else if (event.code === "Escape") {
				if (document.querySelector(":popover-open, [data-vp-menu] > [aria-expanded=true]")) return;
				if (editor.finish(true) || view.cancelPendingIkEdit()) return;
				if (view.ikMode && view.ikFocus) view.setIkFocus(null);
				else if (viewportTools().measure) toggleViewportTool("measure");
				else if (view.railDraw) view.setRailDraw(false);
				else if (view.pathDraw) view.setPathDraw(false);
				else if (view.lookThroughShot) view.exitPreview();
				else view.selectWorkflowMode("scene");
			} else if (event.code === "KeyN") view.noteActions.dropNoteAtPlayhead(view);
			else if (event.code === "Home") view.frameAll();
			else if (event.code === "KeyF") view.frameSelection();
			else if (GIZMO_HOTKEYS[event.code] && !view.ikMode) view.setGizmoMode(GIZMO_HOTKEYS[event.code]);
			else if (["Backspace", "Delete"].includes(event.code) && view.selectedSceneObject && view.pathPointIndex == null) view.deleteSelectedSceneObject();
			else return;
			event.preventDefault();
		}
		window.addEventListener("input", typed, true);
		window.addEventListener("keydown", entered, true);
		window.addEventListener("focusout", left, true);
		window.addEventListener("pointerdown", start, true);
		window.addEventListener("pointerup", end, true);
		window.addEventListener("pointercancel", end, true);
		window.addEventListener("blur", end);
		window.addEventListener("keydown", keydown);
		return () => {
			settle();
			window.removeEventListener("input", typed, true);
			window.removeEventListener("keydown", entered, true);
			window.removeEventListener("focusout", left, true);
			window.removeEventListener("pointerdown", start, true);
			window.removeEventListener("pointerup", end, true);
			window.removeEventListener("pointercancel", end, true);
			window.removeEventListener("blur", end);
			window.removeEventListener("keydown", keydown);
		};
	}, [editor]);
	// A swipe over a number is a press that is held: one undo step, and Escape gives it up.
	useEffect(() => installWheelNumber({
		begin() { editor.startPointer(); editor.beginPointer(); },
		end() { editor.finishPointer(); },
		cancel() { editor.finish(true); editor.finishPointer(); },
	}), [editor]);
	// The browser checks read the mounted cameras. Keep the QA surface local
	// to the page, with no remote transport or application action registry.
	useEffect(() => {
		window.__cozyclay = {
			get editorCam() { return editor.view.editorCamRef.current; },
			get shotCam() { return editor.view.shotCamRef.current; },
			get rigA() { return editor.view.activeRig; },
			get ikChains() { return editor.view.ikChains; },
			get tlFrame() { return playbackFrame(); },
			setFrame: frame => editor.view.setTlFrame(frame),
		};
		return () => { delete window.__cozyclay; };
	}, [editor]);
}
