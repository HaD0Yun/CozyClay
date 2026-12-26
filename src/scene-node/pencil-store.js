import { useSyncExternalStore } from "react";
import { cleanStrokes } from "../pencil-strokes.js";
import { createStableItemId } from "../stable-items.js";

export const PENCIL_COLORS = ["#ffbf47", "#ff5a5f", "#38bdf8"];
let color = PENCIL_COLORS[0];
const listeners = new Set();

export const pencilColor = () => color;
export function setPencilColor(next) {
	color = next;
	for (const fn of listeners) fn();
}
export function usePencilColor() {
	return useSyncExternalStore(fn => { listeners.add(fn); return () => listeners.delete(fn); }, pencilColor, pencilColor);
}

// The strokes belong to the scene: they are saved, undone and carried along with it like everything else drawn by hand.
export function pencilActions(editor) {
	const change = update => editor.edit(scene => {
		const before = scene.pencil ?? [], pencil = update(before);
		return pencil.length === before.length ? scene : { ...scene, pencil };
	});
	return {
		"pencil.add"({ points, color: ink = color, on }) {
			const [stroke] = cleanStrokes([{ id: createStableItemId("pencil"), color: ink, points, on }]);
			if (!stroke) throw new Error("A stroke needs points: two or more [x, y, z] in metres.");
			change(strokes => [...strokes, stroke]);
			return { affectedIds: [stroke.id] };
		},
		// The same line drawn another way. It gets an ID of its own, so that undo brings the other one back as it was.
		"pencil.replace"({ id, points, on }) {
			const next = createStableItemId("pencil");
			editor.edit(scene => ({ ...scene, pencil: (scene.pencil ?? []).flatMap(stroke => stroke.id === id ? cleanStrokes([{ ...stroke, id: next, points, on: on ?? stroke.on }]) : [stroke]) }));
			return { affectedIds: [next] };
		},
		"pencil.undo": () => change(strokes => strokes.slice(0, -1)),
		"pencil.clear": () => change(() => []),
	};
}

// Before strokes were part of the scene they had an entry of their own, by scene ID. A scene that has its own strokes,
// also none after a clear, was brought over already.
export function withOldStrokes(document, storage) {
	let kept;
	try { kept = JSON.parse(storage.getItem("cozyclay.scene-pencil.v1"))?.scenes; } catch { /* nothing to bring over */ }
	if (!kept) return document;
	return { ...document, scenes: document.scenes.map(scene => {
		const pencil = scene.pencil ? [] : cleanStrokes(kept[scene.id]);
		return pencil.length ? { ...scene, pencil } : scene;
	}) };
}
