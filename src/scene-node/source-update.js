import { sameJson } from "../same-json.js";
import { updateCameraBlock } from "../camera-block.js";
import { clampRailRange } from "../camera-rail-schedule.js";

// Generated IDs belong to the editor session. Compare authored values across
// independent module loads, including the actual camera keys and rail geometry.
const signature = value => JSON.stringify(value, (key, item) => key === "id" ? undefined : item);
const cameraSignature = shot => signature({
	camera: shot.camera,
	cameraKeys: shot.cameraKeys,
	optics: shot.optics,
	review: shot.review,
	subjectIds: shot.subjectIds,
});
// A lens the user chose is apart from the camera's way: the module may still move the camera under it.
const lensOf = shot => {
	const [first, ...rest] = (shot.cameraKeys ?? []).map(key => key.framing.fovDeg);
	return rest.every(fov => fov === first) ? first : undefined;
};
const waySignature = shot => signature({ camera: { ...shot.camera, focalMm: null }, optics: shot.optics, review: shot.review, subjectIds: shot.subjectIds,
	cameraKeys: shot.cameraKeys?.map(key => ({ ...key, framing: { ...key.framing, fovDeg: 0 } })) });
const withLens = (shot, from) => ({ ...shot, camera: updateCameraBlock(shot.camera, { focalMm: from.camera?.focalMm ?? null }),
	cameraKeys: shot.cameraKeys.map(key => ({ ...key, framing: { ...key.framing, fovDeg: lensOf(from) } })) });
const sameRange = (a, b) => a?.startFrame === b?.startFrame && a.endFrame === b.endFrame;
const overlaps = (a, b) => a.startFrame <= b.endFrame && a.endFrame >= b.startFrame;
/** Whether the module has this shot as it is: its frames and its camera. */
export const fromModule = (shot, moduleShots) => moduleShots.some(row => sameRange(row, shot) && cameraSignature(row) === cameraSignature(shot));
const roots = objects => new Map(objects.map(row => [row.id, row]));
const authoredFields = ["name", "x", "y", "z"];
const MAX_FRAME_COUNT = 28800;

// Save just the defaults needed for a three-way merge after a closed-tab edit.
export function sourceDefaults({ id, name, objects, shotDocument, stage }) {
	const { frameCount, shots } = shotDocument;
	return { id, name, shotAspect: stage.shotAspect, objects: objects.map(({ id, name, x, y, z }) => ({ id, name, x, y, z })),
		frameCount, cuts: shots.map(shot => ({ startFrame: shot.startFrame, endFrame: shot.endFrame, data: signature(shot) })) };
}

function parseCut(cut) {
	const parsed = JSON.parse(cut.data);
	return { ...parsed, startFrame: cut.startFrame, endFrame: cut.endFrame, cam: cameraSignature(parsed), way: waySignature(parsed) };
}

function retimeShot(shot, startFrame, endFrame) {
	if (shot.startFrame === startFrame && shot.endFrame === endFrame) return shot;
	const shift = startFrame - shot.startFrame;
	const byFrame = new Map();
	for (const key of shot.cameraKeys ?? []) {
		const frame = Math.max(startFrame, Math.min(endFrame, key.frame + shift));
		byFrame.set(frame, frame === key.frame ? key : { ...key, frame });
	}
	const cameraKeys = [...byFrame.values()].sort((a, b) => a.frame - b.frame);
	const range = shot.camera?.railFollow;
	const camera = range?.mode === "range"
		? updateCameraBlock(shot.camera, { railFollow: { mode: "range", ...clampRailRange(range, endFrame - startFrame + 1) } })
		: shot.camera;
	return { ...shot, startFrame, endFrame, cameraKeys, camera };
}

function shiftShot(shot, delta) {
	if (!delta) return shot;
	return {
		...shot,
		startFrame: shot.startFrame + delta,
		endFrame: shot.endFrame + delta,
		cameraKeys: (shot.cameraKeys ?? []).map(key => ({ ...key, frame: key.frame + delta })),
	};
}

function mergeCut(existing, prev, fresh) {
	const nameEdited = existing.name !== prev.name;
	const cameraEdited = cameraSignature(existing) !== prev.cam;
	const name = nameEdited ? existing.name : fresh.name;
	if (!cameraEdited) {
		if (sameRange(existing, fresh) && name === existing.name && cameraSignature(fresh) === prev.cam) return existing;
		return { ...fresh, id: existing.id, name };
	}
	if (waySignature(existing) === prev.way && lensOf(existing) !== undefined) return { ...withLens(fresh, existing), id: existing.id, name };
	const base = retimeShot(existing, fresh.startFrame, fresh.endFrame);
	return base === existing && name === existing.name ? existing : { ...base, name };
}

function matchPreviousCuts(nextShots, matched) {
	const byNext = new Map(), usedPrev = new Set();
	for (const [pi, pair] of matched) {
		const ni = nextShots.findIndex((n, idx) => !byNext.has(idx) && sameRange(n, pair.prev));
		if (ni >= 0) { byNext.set(ni, pair); usedPrev.add(pi); }
	}
	const only = (name, rows) => rows.filter(row => row.name === name).length === 1;
	for (const [pi, pair] of matched) {
		if (usedPrev.has(pi) || !only(pair.prev.name, nextShots)) continue;
		const ni = nextShots.findIndex((n, idx) => !byNext.has(idx) && n.name === pair.prev.name);
		if (ni >= 0) { byNext.set(ni, pair); usedPrev.add(pi); }
	}
	for (const [pi, pair] of matched) {
		if (usedPrev.has(pi)) continue;
		const ni = nextShots.findIndex((n, idx) => !byNext.has(idx) && n.startFrame === pair.prev.startFrame);
		if (ni >= 0) { byNext.set(ni, pair); usedPrev.add(pi); }
	}
	for (const [pi, pair] of matched) {
		if (usedPrev.has(pi)) continue;
		const n = nextShots[pi];
		if (n && !byNext.has(pi) && n.name === pair.prev.name) { byNext.set(pi, pair); usedPrev.add(pi); }
	}
	return byNext;
}

function cameraEdits(current, previous, next) {
	if (!current) return current;
	const prevCuts = previous.cuts.map(parseCut);
	const curShots = current.shots, nextShots = next.shots;
	const matched = new Map(), matchedCur = new Set();
	for (let i = 0; i < prevCuts.length; i++) {
		const prev = prevCuts[i];
		const shot = curShots.find(row => sameRange(row, prev));
		if (shot) { matched.set(i, { prev, shot }); matchedCur.add(shot); }
	}
	const tailShots = [], pinnedUser = [];
	for (const shot of curShots) {
		if (matchedCur.has(shot)) continue;
		if (shot.startFrame >= previous.frameCount) tailShots.push(shot);
		else pinnedUser.push(shot);
	}
	const deletedPrev = prevCuts.filter((prev, i) => !matched.has(i) && !pinnedUser.some(shot => overlaps(shot, prev)));
	const tailEnd = tailShots.length ? Math.max(...tailShots.map(shot => shot.endFrame + 1)) : previous.frameCount;
	const manualFrameCount = current.frameCount !== tailEnd;
	const baseFrameCount = manualFrameCount ? current.frameCount : next.frameCount;
	const pairs = matchPreviousCuts(nextShots, matched);
	const placedNext = [], blockedNext = [], usedExisting = new Set();
	for (let i = 0; i < nextShots.length; i++) {
		const fresh = nextShots[i];
		if ((manualFrameCount && fresh.endFrame >= baseFrameCount) || pinnedUser.some(shot => overlaps(shot, fresh))) {
			blockedNext.push(fresh);
			continue;
		}
		// A cut the user deleted stays away. Another cut in its frames is a new one.
		if (deletedPrev.some(prev => overlaps(prev, fresh) && (prev.name === fresh.name || sameRange(prev, fresh)))) continue;
		const pair = pairs.get(i);
		if (pair) {
			usedExisting.add(pair.shot);
			placedNext.push(mergeCut(pair.shot, pair.prev, fresh));
		} else placedNext.push(fresh);
	}
	const keptMatched = [];
	for (const { shot } of matched.values()) {
		if (usedExisting.has(shot) || !blockedNext.some(fresh => overlaps(fresh, shot))) continue;
		if (placedNext.some(other => overlaps(other, shot)) || pinnedUser.some(other => overlaps(other, shot))) continue;
		keptMatched.push(shot);
	}
	const rawDelta = manualFrameCount ? 0 : next.frameCount - previous.frameCount;
	const maxTailEnd = tailShots.length ? Math.max(...tailShots.map(shot => shot.endFrame)) : -1;
	const delta = rawDelta > 0 && maxTailEnd + rawDelta >= MAX_FRAME_COUNT
		? Math.max(0, MAX_FRAME_COUNT - 1 - maxTailEnd) : rawDelta;
	const placedBody = [...placedNext, ...pinnedUser, ...keptMatched];
	const placedTail = [];
	for (const shot of tailShots) {
		const moved = shiftShot(shot, delta);
		if (moved.startFrame >= 0 && moved.endFrame < MAX_FRAME_COUNT && !placedBody.some(other => overlaps(other, moved))) {
			placedTail.push(moved);
		} else if (!placedBody.some(other => overlaps(other, shot))) {
			placedTail.push(shot);
		}
	}
	const shots = [...placedBody, ...placedTail].sort((a, b) => a.startFrame - b.startFrame);
	const frameCount = Math.min(MAX_FRAME_COUNT, Math.max(baseFrameCount, ...shots.map(shot => shot.endFrame + 1)));
	if (frameCount === current.frameCount && shots.length === curShots.length && shots.every((shot, i) => shot === curShots[i])) {
		return current;
	}
	return { ...current, shots, frameCount };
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
		// What was made by hand remains when the source object it hung on goes away. A copy of that object has nothing left to draw.
		const gone = id => id && before.has(id) && !present.has(id);
		const letGo = row => gone(row.parent) ? { ...row, parent: null } : row;
		const repaired = objects.filter(row => !gone(row.sourceRoot)).map(letGo);
		const aspect = (previous.shotAspect ?? scene.stage.shotAspect) === scene.stage.shotAspect ? next.stage.shotAspect : scene.stage.shotAspect;
		const held = scene.stage.characters.some(row => gone(row.parent));
		const stage = held || aspect !== scene.stage.shotAspect
			? { ...scene.stage, shotAspect: aspect, characters: held ? scene.stage.characters.map(letGo) : scene.stage.characters } : scene.stage;
		const shotDocument = cameraEdits(scene.shotDocument, previous, next.shotDocument);
		const unchanged = scene.id === next.id && scene.name === name && shotDocument === scene.shotDocument && stage === scene.stage && sameJson(repaired, scene.objects);
		const result = unchanged ? scene : { ...scene, name, id: next.id, objects: repaired, shotDocument, stage };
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

const handFields = ["name", "x", "y", "z", "rotX", "rot", "rotZ", "scaleX", "scaleY", "scaleZ", "hidden"];
/** What the user's own edits hold against the module: the fields of its objects, and its objects they removed. */
export function handEdits(objects, moduleObjects) {
	const now = roots(objects);
	return {
		fields: new Map(moduleObjects.map(row => [row.id, now.has(row.id) ? handFields.filter(field => now.get(row.id)[field] !== row[field]) : []])),
		removed: moduleObjects.filter(row => !now.has(row.id)).map(({ id, name }) => ({ id, name })),
	};
}
