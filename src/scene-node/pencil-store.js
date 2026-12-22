import { useSyncExternalStore } from "react";

export const PENCIL_COLORS = ["#ffbf47", "#ff5a5f", "#38bdf8", "#f4f4f5"];
const STORAGE_KEY = "cozyclay.scene-pencil.v1";
const VERSION = 1;

let state = { strokes: [], color: PENCIL_COLORS[0] };
let binding = { storage: null, sceneId: null, readOnly: false };
const listeners = new Set();
const emit = () => { for (const fn of listeners) fn(); };

function cleanPoint(point) {
	if (!Array.isArray(point) || point.length !== 3) return null;
	return point.every(Number.isFinite) ? [point[0], point[1], point[2]] : null;
}

function cleanStroke(stroke, ids) {
	if (!stroke || typeof stroke !== "object" || Array.isArray(stroke)) return null;
	if (typeof stroke.id !== "string" || !stroke.id || ids.has(stroke.id)) return null;
	if (typeof stroke.color !== "string" || !stroke.color.trim()) return null;
	if (!Array.isArray(stroke.points) || stroke.points.length < 2) return null;
	const points = [];
	for (const point of stroke.points) {
		const clean = cleanPoint(point);
		if (!clean) return null;
		points.push(clean);
	}
	ids.add(stroke.id);
	return { id: stroke.id, color: stroke.color, points };
}

function sanitizeStrokes(raw) {
	if (!Array.isArray(raw)) return [];
	const ids = new Set(), out = [];
	for (const entry of raw) {
		const clean = cleanStroke(entry, ids);
		if (!clean) return [];
		out.push(clean);
	}
	return out;
}

function readSceneMap(storage) {
	if (!storage) return {};
	let raw;
	try { raw = storage.getItem(STORAGE_KEY); }
	catch { return {}; }
	if (raw == null) return {};
	try {
		const parsed = JSON.parse(raw);
		if (!parsed || typeof parsed !== "object" || Array.isArray(parsed)) return {};
		if (parsed.version > VERSION) return null;
		if (parsed.version !== VERSION || !parsed.scenes || typeof parsed.scenes !== "object" || Array.isArray(parsed.scenes)) return {};
		const scenes = {};
		for (const [id, list] of Object.entries(parsed.scenes)) {
			const clean = sanitizeStrokes(list);
			if (clean.length) scenes[id] = clean;
		}
		return scenes;
	} catch { return {}; }
}

function persist(strokes) {
	const { storage, sceneId, readOnly } = binding;
	if (!storage || !sceneId || readOnly) return;
	const scenes = readSceneMap(storage);
	if (scenes === null) return;
	if (strokes.length) scenes[sceneId] = strokes;
	else delete scenes[sceneId];
	try { storage.setItem(STORAGE_KEY, JSON.stringify({ version: VERSION, scenes })); }
	catch { /* Session only when storage is unavailable or full. */ }
}

export function bindPencilStrokes(storage, sceneId, { readOnly = false } = {}) {
	const next = { storage: storage ?? null, sceneId: sceneId ?? null, readOnly: Boolean(readOnly) };
	if (binding.storage === next.storage && binding.sceneId === next.sceneId && binding.readOnly === next.readOnly) return;
	binding = next;
	const scenes = next.storage && next.sceneId ? readSceneMap(next.storage) : {};
	const strokes = scenes && next.sceneId ? (scenes[next.sceneId] ?? []) : [];
	if (state.strokes.length || strokes.length) {
		state = { ...state, strokes };
		emit();
	}
}

export function pencilState() { return state; }
export function setPencilColor(color) {
	if (typeof color !== "string" || color === state.color) return;
	state = { ...state, color };
	emit();
}
export function addPencilStroke(stroke) {
	const clean = cleanStroke(stroke, new Set(state.strokes.map(s => s.id)));
	if (!clean) return;
	state = { ...state, strokes: [...state.strokes, clean] };
	persist(state.strokes);
	emit();
}
export function undoPencilStroke() {
	if (!state.strokes.length) return;
	state = { ...state, strokes: state.strokes.slice(0, -1) };
	persist(state.strokes);
	emit();
}
export function clearPencilStrokes() {
	if (!state.strokes.length) return;
	state = { ...state, strokes: [] };
	persist(state.strokes);
	emit();
}
function subscribe(fn) { listeners.add(fn); return () => listeners.delete(fn); }
export function usePencilState() { return useSyncExternalStore(subscribe, pencilState, pencilState); }
