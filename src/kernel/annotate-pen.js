// The stage half of Annotate on the kernel view (context-chips.js): with the pen armed from the rail's Annotate cell,
// a press on the viewport canvas marks what is under it. A click marks one point, a closed loop rings what lies inside
// it (down to a character's joints), an open stroke runs along a body, an object or the floor; the line draws live
// while it moves. Every unsent mark stays drawn with its number, brighter while its chip is hovered; Cmd/Ctrl+Z takes
// the newest mark back (Shift redoes it) before the scene's own undo; Esc leaves the tool. A timeline note armed for its
// bone takes the next click on its character. Port of the event half of context-chip-tools.jsx (deleted with the
// three.js mount, ef6f19b7): what lies under the pointer, the reading of a finished drawing and the marks on the stage
// are the viewport module's (crate cc-viewport annotate_pen.rs). Installed by view-shadow.js.
import { disarmViewportSketch, subscribeViewportSketch, viewportSketch } from "../viewport-sketch.js";
import { readHighlightedMark, readMarks, redoMark, subscribeMarks, undoMark, updateMark } from "../context-chips.js";
import { createMark } from "../context-chip-actions.js";

const STROKE_STEP_PX = 4; // a new stroke sample every few pixels of pointer travel
const CLICK_PX = 6; // a press that travels less than this is a click: a point mark
const typing = (target) => Boolean(target && (target.isContentEditable || /^(INPUT|TEXTAREA|SELECT)$/.test(String(target.tagName ?? ""))));

/**
 * Installs the pen on the kernel view's `canvas`. `call(method, params)` asks the viewport module for the session
 * (annotate.*); `repaint()` asks for a paint; `opened()` says whether the session is open. Answers the uninstall.
 */
export function installAnnotatePen({ call, canvas, repaint, opened }) {
	const ask = (method, params) => { if (!opened()) return null; try { return call(method, params); } catch { return null; } };
	let live = null;
	// The marks the stage draws: the unsent marks, the drawing in progress and the hovered mark's number.
	const show = () => {
		const marks = readMarks().map((mark) => ({ n: mark.n, points: mark.points ?? [], anchor: mark.local?.anchor ?? null }));
		ask("annotate.marks", { marks, live, highlighted: readHighlightedMark() });
		repaint();
	};
	const showLive = (points) => {
		live = points;
		window.__cozyclayRouteSketch = { livePoints: points?.length ?? 0 }; // QA read: the live drawing's point count
		show();
	};
	// A mark made off the stage (a timeline note) gets its place in the picture from its anchor.
	const place = () => {
		for (const mark of readMarks()) if (!mark.screen?.length && mark.local?.anchor) {
			const at = ask("annotate.screen", { point: mark.local.anchor });
			if (at) updateMark(mark.id, { screen: [at] });
		}
	};

	let drawing = null;
	const onMove = (event) => {
		if (!drawing) return;
		event.preventDefault();
		const last = drawing.screen.at(-1);
		drawing.travel = Math.max(drawing.travel, Math.hypot(event.clientX - drawing.screen[0].x, event.clientY - drawing.screen[0].y));
		if (Math.hypot(event.clientX - last.x, event.clientY - last.y) < STROKE_STEP_PX) return;
		const at = ask("annotate.hit", { x: event.clientX, y: event.clientY });
		if (!at) return;
		drawing.screen.push({ x: event.clientX, y: event.clientY });
		drawing.hits.push(at);
		if (at.floor) drawing.floor.push(at.floor);
		showLive(drawing.hits.map((hit) => hit.point));
	};
	const stop = () => {
		drawing = null;
		window.removeEventListener("pointermove", onMove, true);
		window.removeEventListener("pointerup", onUp, true);
		showLive(null);
	};
	const onUp = (event) => {
		if (!drawing) return;
		event.preventDefault();
		event.stopPropagation();
		const done = drawing;
		stop();
		// A click (or a drag under CLICK_PX) marks the point under it; anything longer is a loop or a stroke.
		if (done.travel < CLICK_PX || done.hits.length < 2) {
			const [screen] = ask("annotate.read", { screen: [done.screen[0]], hits: [done.hits[0]], floor: [] })?.screen ?? [];
			createMark("pen", { shape: "point", hit: done.hits[0].hit, points: [done.hits[0].point], screen: screen ? [screen] : [] });
		} else {
			const read = ask("annotate.read", { screen: done.screen, hits: done.hits, floor: done.floor });
			if (read) createMark("pen", read);
		}
	};
	const onDown = (event) => {
		const { tool, note } = viewportSketch();
		if (event.button !== 0 || event.target !== canvas || (!tool && !note)) return;
		if (note) {
			// The body under the click names the note's bone; a click beside it leaves the note armed.
			const bone = ask("annotate.bone", { x: event.clientX, y: event.clientY, characterId: note.characterId });
			if (!bone) return;
			event.preventDefault();
			event.stopImmediatePropagation();
			note.onBone?.(bone);
			return;
		}
		event.preventDefault();
		event.stopImmediatePropagation();
		const at = ask("annotate.hit", { x: event.clientX, y: event.clientY });
		if (!at) return;
		// preventDefault keeps focus where it was: a composer left focused would keep Cmd/Ctrl+Z as its text undo.
		if (typing(document.activeElement)) document.activeElement.blur();
		drawing = { screen: [{ x: event.clientX, y: event.clientY }], hits: [at], floor: at.floor ? [at.floor] : [], travel: 0 };
		showLive([at.point]);
		window.addEventListener("pointermove", onMove, true);
		window.addEventListener("pointerup", onUp, true);
	};
	const onKey = (event) => {
		if (event.key === "Escape" && (viewportSketch().tool || viewportSketch().note || drawing)) { stop(); disarmViewportSketch(); return; }
		// Unsent marks own Cmd/Ctrl+Z: the newest goes first, before any scene edit is undone.
		if (!["KeyZ", "KeyY"].includes(event.code) || !(event.metaKey || event.ctrlKey) || event.altKey || typing(event.target) || typing(document.activeElement)) return;
		if (event.shiftKey || event.code === "KeyY" ? redoMark() : undoMark()) { event.preventDefault(); event.stopImmediatePropagation(); }
	};
	// While the pen is armed the stage only draws: the mouse events and clicks that select, or that start a gizmo
	// drag, never reach the canvas's other listeners. The right button (the camera) passes.
	const swallow = (event) => { if (viewportSketch().tool && event.target === canvas && event.button === 0) event.stopImmediatePropagation(); };
	const swallowed = ["mousedown", "mouseup", "click", "dblclick"];
	for (const type of swallowed) window.addEventListener(type, swallow, true);
	window.addEventListener("pointerdown", onDown, true);
	window.addEventListener("keydown", onKey, true);
	// The armed tool on the page root (the canvas's cursor reads it).
	const armed = () => {
		const { tool, note } = viewportSketch(), root = document.documentElement, name = tool ?? (note ? "note" : null);
		if (name) root.dataset.viewportSketch = name; else delete root.dataset.viewportSketch;
	};
	const unsketch = subscribeViewportSketch(armed);
	const unmarks = subscribeMarks(() => { place(); show(); });
	armed();
	place();
	show();
	return () => {
		for (const type of swallowed) window.removeEventListener(type, swallow, true);
		window.removeEventListener("pointerdown", onDown, true);
		window.removeEventListener("keydown", onKey, true);
		stop();
		unsketch();
		unmarks();
		delete document.documentElement.dataset.viewportSketch;
	};
}
