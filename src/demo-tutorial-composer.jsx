// The demo tutorial's stand-in for the Agent box (demo-tutorial.jsx): a layer laid exactly over the real composer of
// the Agent panel, so the visitor drops the photo, watches the prompt being typed and presses Send where they will
// do it for real. It looks like the composer (its colours are read from the real one) and sends nothing anywhere:
// Send hands back to the tutorial, which plays the stored result.
import { useEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { ko } from "./locale.js";

const box = (element) => {
	const rect = element?.getBoundingClientRect();
	return rect && rect.width > 0 ? { left: rect.left, top: rect.top, width: rect.width, height: rect.height } : null;
};

/** The first opaque colour from the element up (the composer may draw on its panel's fill); null: the theme's panel. */
function fillOf(element) {
	for (let node = element; node && node !== document.documentElement; node = node.parentElement) {
		const color = getComputedStyle(node).backgroundColor;
		if (/^rgb\(/.test(color ?? "")) return color; // opaque only: a glass fill would let the real composer show through
	}
	return null;
}

/** Where the real composer and its send button are, followed while the layer is up (the panel can move or resize). */
function useComposerPlace(active) {
	const [place, setPlace] = useState(null);
	useEffect(() => {
		if (!active) return undefined;
		const read = () => {
			const composer = document.querySelector(".studio-agent-inspector .agent-composer, .agent-composer");
			const frame = box(composer);
			if (!frame) return setPlace(null);
			const style = getComputedStyle(composer);
			setPlace({
				frame,
				send: box(composer.querySelector(".agent-send")),
				fill: fillOf(composer),
				color: style.color,
				radius: style.borderRadius,
				font: style.font,
			});
		};
		read();
		const timer = setInterval(read, 250);
		window.addEventListener("resize", read);
		return () => { clearInterval(timer); window.removeEventListener("resize", read); };
	}, [active]);
	return active ? place : null;
}

/** Inside the stand-in's box (the drop target of the photo drag). */
const insideComposer = (x, y) => {
	const rect = document.querySelector(".demo-composer")?.getBoundingClientRect();
	return Boolean(rect) && x >= rect.left && x <= rect.right && y >= rect.top && y <= rect.bottom;
};

/**
 * The photo drag, with the pointer (not the browser's drag and drop, whose ghost is a thumbnail): the photo follows
 * the pointer at full size and lands when it is let go over the stand-in. A press without a move lands it too.
 * Returns { start, drag } — start: the photo's onPointerDown; drag: { x, y, hot } while dragging, else null.
 */
export function usePhotoDrag(onLand) {
	const [drag, setDrag] = useState(null);
	const moved = useRef(false);
	useEffect(() => {
		if (!drag) return undefined;
		const move = (event) => { moved.current = true; setDrag({ x: event.clientX, y: event.clientY, hot: insideComposer(event.clientX, event.clientY) }); };
		const up = (event) => {
			setDrag(null);
			if (!moved.current || insideComposer(event.clientX, event.clientY)) onLand?.();
		};
		window.addEventListener("pointermove", move);
		window.addEventListener("pointerup", up, { once: true });
		return () => { window.removeEventListener("pointermove", move); window.removeEventListener("pointerup", up); };
	}, [drag !== null]); // eslint-disable-line react-hooks/exhaustive-deps -- listeners live for one drag
	const start = (event) => { event.preventDefault(); moved.current = false; setDrag({ x: event.clientX, y: event.clientY, hot: false }); };
	return { start, drag };
}

/**
 * state: attach (waiting for the photo), typing, ready (Send is live); any other state takes the layer away.
 * photo: the image url shown as the attachment once dropped; text: the prompt as typed so far; hot: the dragged photo
 * is over the stand-in.
 */
export default function ComposerStage({ state, photo, text, hot = false, onSend }) {
	const active = state === "attach" || state === "typing" || state === "ready";
	const place = useComposerPlace(active);
	if (!active || !place) return null;
	const { frame, send } = place;
	return createPortal(
		<div
			className="demo-composer"
			data-state={state}
			data-over={hot ? 1 : 0}
			style={{ left: frame.left, top: frame.top, width: frame.width, height: frame.height, background: place.fill ?? undefined, color: place.color, borderRadius: place.radius, font: place.font }}
		>
			{state === "attach" ? (
				<span className="demo-composer-hint">{ko("Drop the photo here", "여기에 사진을 놓으세요", "把照片放在这里")}</span>
			) : (
				<>
					{photo && <img className="demo-composer-photo" src={photo} alt="" />}
					<span className="demo-composer-text">{text}{state === "typing" && <i className="demo-tutorial-caret" />}</span>
				</>
			)}
			{state === "ready" && (
				<button
					type="button"
					className="demo-composer-send"
					data-testid="demo-tutorial-send"
					aria-label={ko("Send", "보내기", "发送")}
					style={send ? { left: send.left - frame.left - 6, top: send.top - frame.top - 6, width: send.width + 12, height: send.height + 12 } : undefined}
					onClick={onSend}
				>
					↑
				</button>
			)}
		</div>,
		document.body,
	);
}
