// The fix a disabled control's hint offers beside it (#1431, friction-hint.js). Only fixes the Studio can do in one
// click are offered; a control whose reason is "type something" or "pick one of these" gets the reason alone.
import { useEffect, useRef } from "react";
import { ko } from "./locale.js";
import { characterCapabilities } from "./character-kind.js";
import { NEW_CHARACTER_MODEL } from "./scenes.js";
import { setHintFixes } from "./friction-hint.js";
import { useStudioShell } from "./shell/studio-shell-context.js";

// Controls that need a posable character: with none on the stage, the fix adds the Cube figure.
const NEEDS_RIG = new Set(["mode_pose", "tool_ik", "tool_pin"]);
const WAIT_MS = 100, WAIT_TRIES = 30;

const ADD_FIGURE_LABEL = () => ko("Add a figure", "인형 추가", "添加人偶");
const BACK_TO_STAGE_LABEL = () => ko("Back to Stage", "배치로 돌아가기", "返回布置");

/** The fix for `control` given the Studio's state, or null: `{ id, label }` (the hook binds `run`). */
export function hintFixFor(control, { characters = [], workflowMode = "scene" } = {}) {
	if (NEEDS_RIG.has(control) && !characters.some((entry) => characterCapabilities(entry).pose)) return { id: control === "mode_pose" ? "add_figure_pose" : "add_figure", label: ADD_FIGURE_LABEL() };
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
		const run = () => {
			const now = latest.current;
			if (fix.id === "stage") return void now?.selectWorkflowMode?.("scene");
			const before = now?.characters?.length ?? 0;
			now?.spawnCharacter?.(NEW_CHARACTER_MODEL, before, 0);
			if (fix.id !== "add_figure_pose") return;
			// Pose waits on the figure's row: the click's closure still has the old cast.
			let tries = 0;
			const enter = () => {
				if ((latest.current?.characters?.length ?? 0) > before) return void latest.current?.selectWorkflowMode?.("pose");
				if ((tries += 1) < WAIT_TRIES) setTimeout(enter, WAIT_MS);
			};
			setTimeout(enter, 0);
		};
		return { label: fix.label, run };
	}), []);
}
