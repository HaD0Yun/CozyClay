import { sameJson } from "../same-json.js";

// Generated IDs belong to the editor session. Compare authored values across
// independent module loads, including the actual camera keys and rail geometry.
const signature = value => JSON.stringify(value, (key, item) => key === "id" ? undefined : item);
const sameRange = (a, b) => a?.startFrame === b.startFrame && a.endFrame === b.endFrame;
const roots = objects => new Map(objects.map(row => [row.id, row]));
const authoredFields = ["name", "x", "y", "z"];

// Save just the defaults needed for a three-way merge after a closed-tab edit.
export function sourceDefaults({ id, name, objects, shotDocument }) {
	const { frameCount, shots } = shotDocument;
	return { id, name, objects: objects.map(({ id, name, x, y, z }) => ({ id, name, x, y, z })),
		frameCount, cuts: shots.map(shot => ({ startFrame: shot.startFrame, endFrame: shot.endFrame, data: signature(shot) })) };
}

function cameraEdits(current, previous, next) {
	if (!current || current.frameCount !== previous.frameCount || current.shots.length !== previous.cuts.length) return current;
	const generated = next.shots;
	const changes = current.shots.map((shot, i) => signature(shot) !== previous.cuts[i].data);
	const changedLayout = generated.length !== current.shots.length || next.frameCount !== current.frameCount ||
		current.shots.some((shot, i) => !sameRange(previous.cuts[i], shot) || !sameRange(generated[i], shot));
	// A cut made by hand owns its timing. Never splice a new layout through it.
	if (changedLayout && changes.some(Boolean)) return current;
	const shots = generated.map((shot, i) => {
		const existing = current.shots[i];
		if (!existing || !sameRange(existing, shot)) return shot;
		if (changes[i] || signature(shot) === previous.cuts[i].data) return existing;
		return { ...shot, id: existing.id };
	});
	if (shots.length === current.shots.length && shots.every((shot, i) => shot === current.shots[i]) &&
		next.frameCount === current.frameCount) return current;
	return { ...current, shots, frameCount: next.frameCount };
}

export function sourceUpdate(previous, next) {
	const before = roots(previous.objects), after = roots(next.objects);
	const added = next.objects.filter(row => !before.has(row.id));
	const memo = new WeakMap();
	function reconcile(scene) {
		if (memo.has(scene)) return memo.get(scene);
		const name = scene.name === previous.name ? next.name : scene.name;
		const objects = [];
		for (const row of scene.objects) {
			const original = before.get(row.id);
			if (!original) { objects.push(row); continue; }
			const fresh = after.get(row.id);
			if (!fresh) continue;
			let merged = row;
			for (const field of authoredFields) {
				if (row[field] === original[field] && row[field] !== fresh[field]) merged = { ...merged, [field]: fresh[field] };
			}
			objects.push(merged);
		}
		const present = new Set(objects.map(row => row.id));
		for (const row of added) if (!present.has(row.id)) { objects.push(row); present.add(row.id); }
		// A hand-made child remains available when its former source parent goes away.
		const repaired = objects.map(row => row.parent && before.has(row.parent) && !present.has(row.parent) ? { ...row, parent: null } : row);
		const shotDocument = cameraEdits(scene.shotDocument, previous, next.shotDocument);
		const unchanged = scene.id === next.id && scene.name === name && shotDocument === scene.shotDocument && sameJson(repaired, scene.objects);
		const result = unchanged ? scene : { ...scene, name, id: next.id, objects: repaired, shotDocument };
		memo.set(scene, result);
		return result;
	}
	return doc => {
		const source = doc.scenes.find(row => row.id === previous.id);
		if (!source || (previous.id !== next.id && doc.scenes.some(row => row.id === next.id))) return doc;
		const updated = reconcile(source);
		if (source === updated) return doc;
		return { ...doc, activeSceneId: doc.activeSceneId === previous.id ? next.id : doc.activeSceneId,
			scenes: doc.scenes.map(row => row === source ? updated : row) };
	};
}
