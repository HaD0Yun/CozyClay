import { useEffect } from "react";

// Space toggles playback, j/k step the playhead
// but only when focus is outside interactive native controls: a focused
// input/select owns its keys, and Space on a focused button would trigger
// the button's native activation on top of the global toggle. Focus on
// the body or canvas keeps the shortcuts live, and so does a button the
// mouse pressed: Space after a click on "+" plays, it does not add again.
export function useTimelineKeys(handlers) {
	useEffect(() => {
		let pressed = null;
		const onClick = (e) => { if (e.detail > 0) pressed = e.target.closest?.("button") ?? pressed; };
		function onKey(e) {
			if (e.code === "Tab") pressed = null;
			const el = document.activeElement;
			const interactive =
				el &&
				(el.tagName === "INPUT" ||
					el.tagName === "TEXTAREA" ||
					el.tagName === "SELECT" ||
					(el.tagName === "BUTTON" && el !== pressed) ||
					el.isContentEditable);
			if (interactive) return;
			// Keep physical keys working with an IME and while stepping repeatedly.
			if (e.repeat && e.code === "Space") return;
			const h = handlers.current;
			if (e.code === "Space") {
				e.preventDefault();
				h.onPlayToggle?.();
			} else if (e.code === "KeyJ") {
				h.onStep?.(1);
			} else if (e.code === "KeyK") {
				h.onStep?.(-1);
			}
		}
		window.addEventListener("click", onClick, true);
		window.addEventListener("keydown", onKey);
		return () => {
			window.removeEventListener("click", onClick, true);
			window.removeEventListener("keydown", onKey);
		};
	}, [handlers]);
}
