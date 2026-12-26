import { useEffect } from "react";

const typing = (target) => Boolean(target && (target.isContentEditable || /^(INPUT|TEXTAREA|SELECT)$/.test(String(target.tagName ?? ""))));

export function useShotDeleteKey(shots, runStudioAction) {
	useEffect(() => {
		const onKey = (event) => {
			if (event.defaultPrevented || event.isComposing || (event.key !== "Backspace" && event.key !== "Delete")) return;
			if (typing(event.target) || typing(document.activeElement)) return;
			if (document.querySelector('[role="dialog"], [role="menu"]')) return;
			const blocks = [...document.querySelectorAll(".tl-lane.shots .tl-shot-block")];
			const idx = blocks.findIndex((el) => el.classList.contains("selected"));
			if (idx < 0 || !shots?.[idx]) return;
			event.preventDefault();
			runStudioAction("shot.remove", { shotId: shots[idx].id });
		};
		window.addEventListener("keydown", onKey);
		return () => window.removeEventListener("keydown", onKey);
	}, [shots, runStudioAction]);
}
