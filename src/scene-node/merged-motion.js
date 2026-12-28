import { Quaternion, Vector3 } from "three";

// Pose keys merged into the movement of a body: what they changed is kept for every frame, and is there before any key.
const turn = new Quaternion(), step = new Vector3();
const round = value => Math.round(value * 1e6) / 1e6;
const same = ([x, y, z]) => Math.abs(x) + Math.abs(y) + Math.abs(z) < 2e-6;

/** The joints of a body by a name that stays when the module is saved again. */
export function namedJoints({ chains, fkJoints }) {
	const names = new Map();
	for (const [id, { bones }] of chains) bones.forEach((bone, i) => { if (!names.has(bone)) names.set(bone, id + ":" + i); });
	for (const [id, { bone }] of fkJoints) if (!names.has(bone)) names.set(bone, id);
	return names;
}

export function applyMerged(names, merged, frame) {
	for (const [node, name] of names) {
		const span = merged?.[name], i = Math.round(frame) - span?.start;
		if (!span?.q[i]) continue;
		node.quaternion.multiply(turn.fromArray(span.q[i]));
		if (span.p) node.position.add(step.fromArray(span.p[i]));
	}
}

/** The change from `own` to how the joint stands now, as one frame of a span. */
export function changeOf(node, own) {
	return { q: turn.copy(own.quaternion).invert().multiply(node.quaternion).normalize().toArray().map(round), p: step.copy(node.position).sub(own.position).toArray().map(round) };
}

/** `merged` with the changes of the frames from `start` on, { joint: [{ q, p }] }, in place of what it had there. */
export function mergeChanges(merged, start, changes) {
	const result = { ...merged };
	for (const [name, frames] of Object.entries(changes)) {
		const old = merged?.[name], from = Math.min(start, old?.start ?? start), to = Math.max(start + frames.length, old ? old.start + old.q.length : 0);
		const all = Array.from({ length: to - from }, (_, i) => frames[from + i - start]
			?? { q: old?.q[from + i - old.start] ?? [0, 0, 0, 1], p: old?.p?.[from + i - old.start] ?? [0, 0, 0] });
		if (all.every(({ q, p }) => same(q) && same(p))) delete result[name];
		else result[name] = { start: from, q: all.map(({ q }) => q), ...(all.every(({ p }) => same(p)) ? {} : { p: all.map(({ p }) => p) }) };
	}
	return result;
}

/** The frames that were merged, as one stretch { start, end }, or null. */
export function mergedStretch(merged) {
	const spans = Object.values(merged ?? {});
	return spans.length ? { start: Math.min(...spans.map(({ start }) => start)), end: Math.max(...spans.map(({ start, q }) => start + q.length - 1)) } : null;
}
