import { useEffect, useRef } from "react";

const isVisible = (el) => Boolean(el && el.offsetParent !== null && el.getBoundingClientRect().width > 0);

export function useRenameFocus({ editing, inputRef, onCommit, onCancel }) {
	const handlersRef = useRef({ onCommit, onCancel });
	useEffect(() => {
		handlersRef.current = { onCommit, onCancel };
	});

	useEffect(() => {
		if (!editing) return undefined;
		let focused = false;
		let observer = null;
		const tryFocus = () => {
			const el = inputRef.current;
			if (focused || !isVisible(el)) return false;
			el.focus();
			if (document.activeElement !== el) return false;
			focused = true;
			observer?.disconnect();
			observer = null;
			return true;
		};
		if (!tryFocus() && typeof ResizeObserver !== "undefined" && inputRef.current) {
			observer = new ResizeObserver(() => { tryFocus(); });
			observer.observe(inputRef.current);
		}
		const onKeyDown = (event) => {
			if (event.key !== "Escape") return;
			const el = inputRef.current;
			if (!isVisible(el) || document.activeElement === el) return;
			event.stopPropagation();
			handlersRef.current.onCancel();
		};
		const onPointerDown = (event) => {
			const el = inputRef.current;
			if (!isVisible(el) || el.contains(event.target) || document.activeElement === el) return;
			handlersRef.current.onCommit();
		};
		window.addEventListener("keydown", onKeyDown, true);
		window.addEventListener("pointerdown", onPointerDown, true);
		return () => {
			observer?.disconnect();
			window.removeEventListener("keydown", onKeyDown, true);
			window.removeEventListener("pointerdown", onPointerDown, true);
		};
	}, [editing, inputRef]);
}
