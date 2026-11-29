// What a compile changed against the one before it, read from the two clips themselves (compile-tool.mjs): the frames
// on which every body, prop and line is byte-equal in the clip file (every list serializeClip writes by frame: pos, quat, holds,
// points, by, shown), so an answer can say once what stayed and tell only what a change could alter. Also what a whole
// spec or scene sent again differs from the held one in (edit.mjs names an action the same way: id, frame and verb).
//   clipDiff(before, after) -> { frames, changed: [[a, b]], by: { <id>: [[a, b]] }, same, ids } | null (not comparable)
//   spanText(diff) -> the one line an answer gives, or "" when every frame changed
//   specDiff(before, after) -> { replaced, added, removed, same, by: { <id>: n } }
import { spanTag } from "./instances.mjs";

/** Runs of consecutive frames of a sorted list: [[a, b], ...]. */
const runsOf = frames => { const out = []; for (const f of frames) { const r = out.at(-1); if (r && f === r[1] + 1) r[1] = f; else out.push([f, f]); } return out; };
const tag = ([a, b]) => spanTag({ a, b });

/** The frames on which one list of an entry (`width` values a frame) differs, added to out. A list that is not laid out
 *  by frame in both clips (a still prop has one frame; a list one clip lacks) differs on every frame or on none. */
function listFrames(x, y, F, width, out) {
	const framed = l => l != null && l.length === F * width;
	if (!framed(x) || !framed(y)) { if (JSON.stringify(x ?? null) !== JSON.stringify(y ?? null)) for (let f = 0; f < F; f++) out.add(f); return; }
	const same = i => x[i] === y[i] || (typeof x[i] === "object" && JSON.stringify(x[i]) === JSON.stringify(y[i]));
	for (let f = 0; f < F; f++) for (let i = f * width; i < (f + 1) * width; i++) if (!same(i)) { out.add(f); break; }
}
/** What an entry of a clip is apart from its frames (clip.js serializeClip). */
const fixed = e => JSON.stringify([e.id, e.scale ?? 1, e.tint ?? null, e.size ?? null, e.shape ?? null, e.length ?? null, e.thick ?? null, e.segments ?? null]);

/** The frames each body, prop and line changed on between two parsed clips (clip.js serializeClip, read back): null when
 *  they are not of one scene (another frame count, other bodies, props or lines, another scale, tint, size or shape). */
export function clipDiff(before, after) {
	if (!before || !after || before.frameCount !== after.frameCount) return null;
	const F = after.frameCount, J = after.joints?.length ?? 17, entries = c => [...c.characters, ...(c.props ?? []), ...(c.lines ?? [])];
	if (entries(before).map(fixed).join("\u0000") !== entries(after).map(fixed).join("\u0000") || before.characters.length !== after.characters.length || (before.props ?? []).length !== (after.props ?? []).length) return null;
	const all = new Set(), by = {};
	const track = (e, o, lists) => { const set = new Set(); for (const [key, width] of lists) listFrames(o[key], e[key], F, width, set); if (set.size) { by[e.id] = runsOf([...set].sort((a, b) => a - b)); for (const f of set) all.add(f); } };
	const held = c => (c.holds ? c : { ...c, holds: new Array(F).fill(0) }); // a body that holds nothing has no holds (clip.js): none on every frame
	after.characters.forEach((c, k) => track(held(c), held(before.characters[k]), [["pos", J * 3], ["quat", J * 4], ["holds", 1]]));
	(after.props ?? []).forEach((p, k) => track(p, before.props[k], [["pos", 3], ["quat", 4], ["by", 1], ["shown", 1]]));
	(after.lines ?? []).forEach((l, k) => track(l, before.lines[k], [["points", (l.segments + 1) * 3], ["by", 1], ["shown", 1]]));
	return { frames: F, changed: runsOf([...all].sort((a, b) => a - b)), by, same: F - all.size, ids: entries(after).map(e => e.id) };
}

/** The frames of a diff that are byte-equal, as runs. */
const sameRuns = diff => { const out = []; let f = 0; for (const [a, b] of diff.changed) { if (a > f) out.push([f, a - 1]); f = b + 1; } if (f < diff.frames) out.push([f, diff.frames - 1]); return out; };
/** Whether frames a..b all lie in the byte-equal frames of a diff: of the bodies, props and lines named (ids), when any
 *  of them is of the clip, else of all. */
export function allSame(diff, a, b, named = []) {
	if (!diff || a == null || b == null) return false;
	const mine = named.filter(id => diff.ids?.includes(id)), runs = mine.length ? mine.flatMap(id => diff.by[id] ?? []) : diff.changed;
	return !runs.some(([x, y]) => x <= b && a <= y);
}

/** The line is bounded: at most RUNS byte-equal stretches (the longest, with how many there are and their frames in all),
 *  PER_ID changed stretches of one id (else its first and last changed frame and how many), IDS ids (else how many more). */
const RUNS = 8, PER_ID = 4, IDS = 6;
/** The line an answer gives: which frames stayed byte-equal and which changed, by whom; "" when every frame changed. */
export function spanText(diff, against = "the previous compile") {
	if (!diff || !diff.same) return "";
	if (!diff.changed.length) return `unchanged: every frame, byte-equal to ${against}`;
	const same = sameRuns(diff), shown = same.length > RUNS ? same.slice().sort((x, y) => (y[1] - y[0]) - (x[1] - x[0])).slice(0, RUNS).sort((x, y) => x[0] - y[0]) : same, ids = Object.entries(diff.by);
	const who = ids.slice(0, IDS).map(([id, runs]) => `${id} ${runs.length > PER_ID ? `f${runs[0][0]}-${runs.at(-1)[1]} in ${runs.length} stretches` : runs.map(tag).join(" ")}`).join("; ");
	return `unchanged: ${shown.map(tag).join(", ")}${same.length > RUNS ? ` (the ${RUNS} longest of ${same.length} stretches, ${diff.same} frames in all)` : ""}, byte-equal to ${against}; changed: ${who}${ids.length > IDS ? `; and ${ids.length - IDS} more` : ""}`;
}

/** What a whole spec sent differs from the kept one in, action by action (an action named by id, frame and verb, the
 *  nth of a frame and verb by its order): replaced (same name, other options), added, removed, same. */
export function specDiff(before, after) {
	const out = { replaced: 0, added: 0, removed: 0, same: 0, by: {} };
	for (const id of new Set([...Object.keys(before ?? {}), ...Object.keys(after ?? {})])) {
		const name = list => { const n = new Map(); return (Array.isArray(list) ? list : []).map(a => { const k = Array.isArray(a) ? `${a[0]}\u0000${a[1]}` : JSON.stringify(a), i = n.get(k) ?? 0; n.set(k, i + 1); return [`${k}\u0000${i}`, JSON.stringify(a)]; }); };
		const was = new Map(name(before?.[id])), now = new Map(name(after?.[id]));
		let n = 0;
		for (const [k, v] of now) { if (!was.has(k)) { out.added++; n++; } else if (was.get(k) !== v) { out.replaced++; n++; } else out.same++; }
		for (const k of was.keys()) if (!now.has(k)) { out.removed++; n++; }
		if (n) out.by[id] = n;
	}
	return out;
}

/** The lines of a scene or a whole spec sent where the tool held one (held, sent: { scene, spec }, an object where there
 *  is one): a scene that is the held one is said (one that differs is the writer's own change: no line); a spec is the
 *  held one, or so many of its actions differ from the held spec's. */
export function resentLines(held, sent) {
	const is = v => v !== null && typeof v === "object" && !Array.isArray(v), same = (a, b) => JSON.stringify(a) === JSON.stringify(b), out = [];
	if (is(sent.scene) && is(held.scene) && same(sent.scene, held.scene)) out.push("scene: the same as the one the tool held");
	if (is(sent.spec) && is(held.spec)) { const d = specDiff(held.spec, sent.spec); out.push(same(sent.spec, held.spec) ? "spec: the same as the one the tool held" : `spec: as sent, ${d.replaced + d.added + d.removed} of its actions differ from the spec the tool held (${d.replaced} replaced, ${d.added} added, ${d.removed} removed${Object.keys(d.by).length ? `: ${Object.entries(d.by).map(([id, k]) => `${id} ${k}`).join(", ")}` : ""}); ${d.same} the same`); }
	return out;
}
