// The fix a disabled control's hint offers beside it (#1431, friction-hint.js). Only fixes the Studio can do in one
// click are offered; a control whose reason is "type something" or "pick one of these" gets the reason alone.
import { useEffect, useRef } from "react";
import { ko } from "./locale.js";
import { setHintFixes } from "./friction-hint.js";
import { useStudioShell } from "./shell/studio-shell-context.js";

const BACK_TO_STAGE_LABEL = () => ko("Back to Stage", "배치로 돌아가기", "返回布置");

/** The fix for `control` given the Studio's state, or null: `{ id, label }` (the hook binds `run`). */
export function hintFixFor(control, { workflowMode = "scene" } = {}) {
	if (control === "shot_add" && workflowMode === "pose") return { id: "stage", label: BACK_TO_STAGE_LABEL() };
	return null;
}

export function useHintFixes() {
	const shell = useStudioShell();
	const latest = useRef(shell);
	useEffect(() => { latest.current = shell; });
	useEffect(() => setHintFixes((control) => {
		const fix = hintFixFor(control, latest.current ?? {});
		if (!fix) return null;
		const run = () => latest.current?.selectWorkflowMode?.("scene");
		return { label: fix.label, run };
	}), []);
}
