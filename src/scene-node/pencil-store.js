import { useSyncExternalStore } from "react";

export const PENCIL_COLORS = ["#ffbf47", "#ff5a5f", "#38bdf8", "#f4f4f5"];

let state = { strokes: [], color: PENCIL_COLORS[0] };
const listeners = new Set();
const emit = () => { for (const fn of listeners) fn(); };

export function pencilState() { return state; }
export function setPencilColor(color) {
	if (typeof color !== "string" || color === state.color) return;
	state = { ...state, color };
	emit();
}
export function addPencilStroke(stroke) {
	if (!stroke || !Array.isArray(stroke.points) || stroke.points.length < 2) return;
	state = { ...state, strokes: [...state.strokes, stroke] };
	emit();
}
export function undoPencilStroke() {
	if (!state.strokes.length) return;
	state = { ...state, strokes: state.strokes.slice(0, -1) };
	emit();
}
export function clearPencilStrokes() {
	if (!state.strokes.length) return;
	state = { ...state, strokes: [] };
	emit();
}
function subscribe(fn) { listeners.add(fn); return () => listeners.delete(fn); }
export function usePencilState() { return useSyncExternalStore(subscribe, pencilState, pencilState); }
