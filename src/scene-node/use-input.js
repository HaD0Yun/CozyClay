import { useEffect } from "react";
import { GIZMO_HOTKEYS } from "../stage-startup-defaults.js";
import { playbackFrame } from "../motion/playback-frame-store.js";

const modes = { Digit1: "scene", Digit2: "pose", Digit3: "camera" };

export function useInput(editor) {
	useEffect(() => {
		const end = () => editor.finishPointer(false);
		const cancel = () => editor.finishPointer(true);
		function keydown(event) {
			if (event.defaultPrevented || event.isComposing || event.target?.closest?.("input, textarea, select, [contenteditable=true]")) return;
			const view = editor.view;
			if (view.flyingRef.current || document.querySelector("dialog[open], [role=dialog][aria-modal=true]")) return;
			const mod = event.ctrlKey || event.metaKey;
			if (mod && event.code === "KeyZ") {
				if (event.shiftKey) editor.redoScene();
				else if (!view.cancelPendingIkEdit()) editor.undoScene();
			} else if (mod && event.code === "KeyY") editor.redoScene();
			else if (mod && event.code === "KeyD" && view.selectedSceneObject) editor.perform("object.duplicate");
			else if (mod || event.altKey) return;
			else if (modes[event.code]) {
				if (!event.repeat && view.workflowMode !== modes[event.code]) view.selectWorkflowMode(modes[event.code]);
			} else if (event.code === "Escape") {
				if (document.querySelector(":popover-open")) return;
				if (editor.finish(true) || view.cancelPendingIkEdit()) return;
				if (view.railDraw) view.setRailDraw(false);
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
		window.addEventListener("pointerdown", editor.startPointer, true);
		window.addEventListener("pointerup", end);
		window.addEventListener("pointercancel", cancel);
		window.addEventListener("blur", cancel);
		window.addEventListener("keydown", keydown);
		return () => {
			window.removeEventListener("pointerdown", editor.startPointer, true);
			window.removeEventListener("pointerup", end);
			window.removeEventListener("pointercancel", cancel);
			window.removeEventListener("blur", cancel);
			window.removeEventListener("keydown", keydown);
		};
	}, [editor]);
	// The browser checks read the mounted cameras. Keep the QA surface local
	// to the page, with no remote transport or application action registry.
	useEffect(() => {
		window.__cozyclay = {
			get editorCam() { return editor.view.editorCamRef.current; },
			get shotCam() { return editor.view.shotCamRef.current; },
			get poserCam() { return editor.view.poserCamRef.current; },
			get rigA() { return editor.view.activeRig; },
			get ikChains() { return editor.view.ikChains; },
			get tlFrame() { return playbackFrame(); },
			setFrame: frame => editor.view.setTlFrame(frame),
		};
		return () => { delete window.__cozyclay; };
	}, [editor]);
}
