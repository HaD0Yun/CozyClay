// The page's side of the kernel's document (native/kernel/CONTRACT.md 4, 7.1, 7.2): the active scene read as the
// three record collections, the stage envelope, the timeline length and the project's name; what a page scene and a
// kernel scene differ in, written as patch ops (by record and field, for every panel alike); and a delta applied to a
// copy of the document. Pure functions over JSON, no page and no kernel: the page calls them in scene-kernel.js and
// the tests call them in Node.

/** Scenes a delta or a patch reaches: the active one (CONTRACT.md 4.1: the named one, else the first). */
export function activeScene(doc) {
	const scenes = doc?.scenes?.scenes ?? [];
	return scenes.find(scene => scene.id === doc?.scenes?.activeSceneId) ?? scenes[0] ?? null;
}

/** The timeline length a scene holds: its shot document's, else the Studio's default 360 (CONTRACT.md 4.4). */
export const frameCountOf = scene => scene?.shotDocument?.frameCount ?? 360;

const COLLECTIONS = Object.freeze({
	objects: scene => scene?.objects ?? [],
	characters: scene => scene?.stage?.characters ?? [],
	shots: scene => scene?.shotDocument?.shots ?? [],
});
/** Stage fields a patch does not set: the cast rows are records of their own, and the kernel block is the kernel's. */
const STAGE_OWN = new Set(["characters", "kernel"]);
const text = value => JSON.stringify(value ?? null);
const same = (a, b) => text(a) === text(b);

/** The records of collection `name` in `scene`, in document order. */
export const recordsOf = (scene, name) => COLLECTIONS[name](scene);

/**
 * Patch ops that turn kernel scene `kernel` into page scene `page` (and the kernel's project name into `pageName`
 * when given): removed records, added records (before the next record they precede, so the order lands too), the
 * changed fields of each kept record (`set` whole fields, `unset` the ones the page dropped), stage fields, the
 * timeline length and the name. A kept record whose place among the others changed goes out and comes back in place.
 */
export function sceneOps(page, kernel, { pageName, kernelName } = {}) {
	const ops = [];
	for (const name of Object.keys(COLLECTIONS)) {
		const now = recordsOf(page, name), was = recordsOf(kernel, name);
		const nowIds = now.map(row => row.id), wasById = new Map(was.map(row => [row.id, row]));
		const kept = nowIds.filter(id => wasById.has(id));
		const keptBefore = was.map(row => row.id).filter(id => nowIds.includes(id));
		// the first kept record whose place differs: it and every kept record after it are put back in page order
		let moved = keptBefore.findIndex((id, i) => kept[i] !== id);
		const replaced = new Set(moved === -1 ? [] : kept.slice(moved));
		for (const row of was) if (!nowIds.includes(row.id) || replaced.has(row.id)) ops.push({ op: "remove", in: name, id: row.id });
		now.forEach((row, i) => {
			const before = wasById.get(row.id);
			if (!before || replaced.has(row.id)) {
				const next = now.slice(i + 1).find(after => wasById.has(after.id) && !replaced.has(after.id));
				ops.push({ op: "add", in: name, record: row, before: next?.id ?? null });
				return;
			}
			const fields = {}, keys = [];
			for (const [key, value] of Object.entries(row)) if (key !== "id" && !same(value, before[key])) fields[key] = value;
			for (const key of Object.keys(before)) if (!Object.hasOwn(row, key)) keys.push(key);
			if (Object.keys(fields).length) ops.push({ op: "set", in: name, id: row.id, fields });
			if (keys.length) ops.push({ op: "unset", in: name, id: row.id, keys });
		});
	}
	const stage = {};
	for (const [key, value] of Object.entries(page?.stage ?? {})) if (!STAGE_OWN.has(key) && !same(value, kernel?.stage?.[key])) stage[key] = value;
	if (Object.keys(stage).length) ops.push({ op: "stage", fields: stage });
	if (frameCountOf(page) !== frameCountOf(kernel)) ops.push({ op: "timeline", frameCount: frameCountOf(page) });
	if (pageName !== undefined && pageName !== kernelName) ops.push({ op: "project", fields: { name: pageName } });
	return ops;
}

/**
 * Where a page scene and a kernel scene differ, as `{ path, page, kernel }` rows (empty: equal). Compared: every
 * record of the three collections and its order, the stage fields other than the kernel block, the timeline length.
 * `ignore` names stage or shot-document fields the comparison leaves out.
 */
export function sceneDifferences(page, kernel, { ignoreStage = [] } = {}) {
	const rows = [];
	for (const name of Object.keys(COLLECTIONS)) {
		const now = recordsOf(page, name), was = recordsOf(kernel, name);
		if (!same(now.map(r => r.id), was.map(r => r.id))) rows.push({ path: `${name}.order`, page: now.map(r => r.id), kernel: was.map(r => r.id) });
		const wasById = new Map(was.map(row => [row.id, row]));
		for (const row of now) {
			const other = wasById.get(row.id);
			if (!other) continue;
			for (const key of new Set([...Object.keys(row), ...Object.keys(other)])) if (!same(row[key], other[key])) rows.push({ path: `${name}.${row.id}.${key}`, page: row[key], kernel: other[key] });
		}
	}
	const skip = new Set([...STAGE_OWN, ...ignoreStage]);
	for (const key of new Set([...Object.keys(page?.stage ?? {}), ...Object.keys(kernel?.stage ?? {})])) if (!skip.has(key) && !same(page?.stage?.[key], kernel?.stage?.[key])) rows.push({ path: `stage.${key}`, page: page?.stage?.[key], kernel: kernel?.stage?.[key] });
	if (frameCountOf(page) !== frameCountOf(kernel)) rows.push({ path: "shotDocument.frameCount", page: frameCountOf(page), kernel: frameCountOf(kernel) });
	return rows;
}

const clone = value => JSON.parse(JSON.stringify(value));
const collectionOf = (scene, name, make = false) => {
	if (name === "objects") return (scene.objects ??= []);
	if (name === "characters") { if (make) scene.stage ??= {}; return scene.stage ? (scene.stage.characters ??= []) : []; }
	if (make && !scene.shotDocument) scene.shotDocument = { version: 8, frameCount: 360, waypoints: [], shots: [] };
	return scene.shotDocument ? (scene.shotDocument.shots ??= []) : [];
};

/**
 * A copy of `doc` with `delta` applied (CONTRACT.md 7.2): a whole document replaces the copy; else each change
 * replaces, adds or removes a record, puts a collection in order, or sets fields of the stage, the shot document or
 * the project (a field sent as null is removed from the shot document and the project, and set to null on the stage,
 * whose fields the Studio reads with null as unset). Throws when the delta does not start at `revision`.
 */
export function applyDelta(doc, delta, revision) {
	if (delta.document) return clone(delta.document);
	if (revision !== undefined && delta.from !== revision) throw Object.assign(new Error(`the delta starts at revision ${delta.from}, the copy is at ${revision}`), { code: "DELTA_GAP" });
	const next = clone(doc), scene = activeScene(next);
	for (const change of delta.changes ?? []) {
		if (change.in === "project") {
			for (const [key, value] of Object.entries(change.fields)) if (value === null) delete next[key]; else next[key] = value;
		} else if (change.in === "stage") {
			scene.stage ??= {};
			Object.assign(scene.stage, change.fields);
		} else if (change.in === "shotDocument") {
			scene.shotDocument ??= { version: 8, frameCount: 360, waypoints: [], shots: [] };
			for (const [key, value] of Object.entries(change.fields)) if (value === null) delete scene.shotDocument[key]; else scene.shotDocument[key] = value;
		} else if (change.order) {
			const rows = collectionOf(scene, change.in, true), byId = new Map(rows.map(row => [row.id, row]));
			rows.splice(0, rows.length, ...change.order.map(id => byId.get(id)).filter(Boolean));
		} else if (change.id !== undefined) {
			const rows = collectionOf(scene, change.in, change.record !== null), at = rows.findIndex(row => row.id === change.id);
			if (change.record === null) { if (at !== -1) rows.splice(at, 1); }
			else if (at === -1) rows.push(change.record);
			else rows[at] = change.record;
		}
	}
	return next;
}
