import { useEffect, useLayoutEffect, useRef } from "react";

/**
 * A drag on a curve that the scene follows while the hand is still on it. The changes go out at most once per drawn frame,
 * all of them in the one undo step of the press (`send` opens it), and the last one always before the press ends.
 * Escape, undo and a press the system takes away give up the drag: `giveUp` puts everything back.
 */
export function useLiveDrag(held, { send, giveUp, drop }) {
	const waiting = useRef(null), frame = useRef(0), latest = useRef({ send, giveUp, drop });
	useLayoutEffect(() => { latest.current = { send, giveUp, drop }; });
	const flush = () => {
		cancelAnimationFrame(frame.current);
		frame.current = 0;
		const value = waiting.current;
		waiting.current = null;
		if (value) latest.current.send(value);
	};
	const forget = () => { cancelAnimationFrame(frame.current); frame.current = 0; waiting.current = null; };
	const stop = () => { forget(); latest.current.drop(); latest.current.giveUp(); };
	useEffect(() => {
		if (!held) return undefined;
		const key = event => {
			const undoes = (event.ctrlKey || event.metaKey) && (event.code === "KeyZ" || event.code === "KeyY");
			if (event.key !== "Escape" && !undoes) return;
			event.preventDefault();
			event.stopImmediatePropagation();
			stop();
		};
		window.addEventListener("keydown", key, true);
		window.addEventListener("blur", stop);
		return () => {
			window.removeEventListener("keydown", key, true);
			window.removeEventListener("blur", stop);
		};
	}, [held]);
	useEffect(() => forget, []);
	return {
		move(value) { waiting.current = value; frame.current ||= requestAnimationFrame(flush); },
		flush, stop,
	};
}
