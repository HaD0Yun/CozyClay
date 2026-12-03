// What the writer is told of the measured rows (compile-tool.mjs): which rows, how each reads, and its mark against the
// same instance of the previous compile. Every measured row stays in the clip's stats and the run record (harness.mjs
// final.checks); this decides only what an answer says.
//   told row: the measured row as told, with span (the instance it names), spans (every told instance of its key, for
//   the next compile's marks), more (the other told instances, instances.mjs), moreText, unlisted (true for a row past
//   the cap: counted, not listed) and before (the value a settled instance had when it was last told).
import { badness, inARow, rowId } from "./measure.mjs";
import { overlaps } from "./instances.mjs";
import { allSame } from "./span.mjs";

// the rows that are a difference between what the spec asked and what came out (the lean variants)
const ASKED = /^(carryGap|carryIn|gripDrift|gripTurn|cut:|place:|seat:|ride:|balance:|jump:|gap:|body:|heldTurn:|assist:|load:|lift:|low:|palm:)/;
/** At most this many rows are listed in an answer of a clip of PER frames (10 s), and as many more for every PER frames
 *  past it, and at most MORE other instances in one row: the rest are counted. Past MAX_ROWS rows the listed rows'
 *  characters are bounded the same way (ROW_CHARS a row on average): long notes leave out rows by the same rule as a
 *  count past the bound, never under MAX_ROWS rows. */
const MAX_ROWS = 20, MORE = 4, PER = 240, ROW_CHARS = 400;
/** The bound on listed rows of a clip of F frames (20 up to 10 s, then 20 for every 10 s). */
export const rowBound = (F = PER) => Math.max(MAX_ROWS, Math.round(MAX_ROWS * F / PER));
/** Takes rows out of `listed` until the bound of a clip of F frames holds: the kind with the most rows gives up its
 *  least bad row, again and again. -> the rows taken out. */
function trim(listed, F) {
	const bound = rowBound(F), gone = [], chars = () => listed.reduce((n, t) => n + rowText(t).length, 0);
	while (listed.length > bound || (listed.length > MAX_ROWS && chars() > bound * ROW_CHARS)) {
		const n = new Map();
		for (const t of listed) n.set(kind(t), (n.get(kind(t)) ?? 0) + 1);
		const most = [...n].reduce((x, y) => (y[1] > x[1] ? y : x))[0], least = listed.filter(t => kind(t) === most).reduce((x, y) => (badness(y) < badness(x) ? y : x));
		gone.push(least);
		listed.splice(listed.indexOf(least), 1);
	}
	return gone;
}
/** Two values this near each other read as one in an answer (a row prints one decimal): the marks' [same]. */
const SAME = 0.05;
const num = (v, d = 2) => (Math.abs(v) < 0.5 * 10 ** -d ? 0 : v).toFixed(d);
const shown = (r, v) => num(v, r.unit === "m/s" ? 2 : 1);
/** No difference: the row reads as the value the engine gives when nothing differs from what the spec asked (its normal,
 *  measure.mjs). */
const none = r => (r.normal != null && Math.abs(r.value - r.normal) < SAME) || (r.tol != null && r.value <= r.tol); // tol: within the engine's own tolerance (a held place, measure.mjs)
const inSpan = (r, i) => r.frame != null && r.frame >= i.a && r.frame <= i.b;
const kind = r => r.short ?? r.label;
/** What an instance is of: the action a jump is near (its of), a reach row's action (its tag). */
const nameOf = i => i.of ?? i.tag;

/** The rows a variant tells (features: prompt.mjs), each as told. A lean variant tells no row at its normal. A reach
 *  instance the spec's own order of targets settles (reach-why.mjs settledBy) is told at the first compile that has it
 *  and again when its value has moved from the one last told by more than its `settled` (said: Map of those told ->
 *  that value, which this sets); a reach row whose instances are all such and stay is not told, and one whose worst is
 *  such names its worst other instance. Past rowBound(frames) rows, or their characters, the kind with the most rows leaves out its least bad row,
 *  until the bound holds (unlisted: checkLines counts them). */
export function toldRows(rows, feature, said = new Map(), frames = PER) {
	const lean = feature.text === "lean", out = [], id = (r, i) => `${rowId(r)}|${i.tag}`;
	for (const r of rows) {
		const reach = r.key.startsWith("reach:");
		if (!(r.key.startsWith("inside:") ? feature.inside : lean ? ASKED.test(r.key) || (feature.reach && reach && r.value > 10) : !reach) || (lean && none(r))) continue;
		const stays = i => i.settled && said.has(id(r, i)) && Math.abs(said.get(id(r, i)) - i.value) <= i.settled;
		const inst = reach ? (r.inst ?? []).filter(i => !stays(i) && (!lean || i.value > 10)) : r.inst ?? [];
		if (r.inst && !inst.length) continue;
		const main = inst.find(i => inSpan(r, i) && Math.abs(i.value - r.value) < 1e-6) ?? inst.find(i => inSpan(r, i)) ?? inst[0];
		const t = main?.note !== undefined && Math.abs(main.value - r.value) > 1e-6 ? { ...r, value: main.value, frame: main.frame, note: main.note } : { ...r };
		if (main) Object.assign(t, { span: main, spans: inst.map(i => ({ a: i.a, b: i.b, value: i.value, of: nameOf(i) })), more: r.listed ? [] : inst.filter(i => i !== main) });
		t.moreText = !t.more?.length ? "" : `also ${t.more.slice(0, MORE).map(i => `${i.tag}: ${shown(t, i.value)} ${t.unit} @f${i.frame}`).join(", ")}${t.more.length > MORE ? `, and ${t.more.length - MORE} more` : ""}`;
		out.push(t);
	}
	const listed = out.slice();
	for (const t of trim(listed, frames)) t.unlisted = true;
	// said: the settled instances this answer shows, each with the value it shows
	for (const t of listed) for (const i of [t.span, ...(t.more ?? []).slice(0, MORE)]) {
		if (!i?.settled) continue;
		if (i === t.span && said.has(id(t, i))) t.before = said.get(id(t, i));
		said.set(id(t, i), i.value);
	}
	return out;
}

// the row as the branch point told it, then its other instances after the note: "...(note); also <tag>: <value> @f.., ..."
const rowText = t => `${t.label}: ${shown(t, t.value)} ${t.unit}${t.frame != null ? ` @f${t.frame}` : ""}${t.who ? ` ${t.who}` : ""}${t.note ? ` (${t.note})` : ""}${t.moreText ? `; ${t.moreText}` : ""}`;
/** Whether two instances are one difference: of the same action, or with a shared frame. */
const sameInstance = (x, y) => (nameOf(x) != null && nameOf(x) === nameOf(y)) || overlaps(x, y);

/** The previous compile's told row a told row is the same difference as: p, the row of its key (checkLines prevOf); where
 *  both name instances, only the instance of it that is of the same action (nameOf), else the one that shares the most
 *  frames with it (none when no instance of it shares a frame). A settled instance told again: the value it was last told with. */
function previous(t, p) {
	let best = (t.span && p?.spans?.find(i => i.of != null && i.of === nameOf(t.span))) || null, most = 0;
	if (p && (!t.span || !p.spans)) return p;
	if (p && !best) for (const i of p.spans) if (overlaps(t.span, i)) { const n = Math.min(t.span.b, i.b) - Math.max(t.span.a, i.a) + 1; if (n > most) [best, most] = [i, n]; }
	return best ? { ...p, value: best.value } : t.before != null ? { ...t, value: t.before } : null;
}

/** " [was X]" and whether the row got worse, against the same difference of the previous compile. */
function against(row, prev) {
	if (!prev) return { text: " [new]", worse: false };
	if (Math.abs(row.value - prev.value) < SAME) return { text: " [same]", worse: false };
	const worse = badness(row) - badness(prev) > Math.max(0.05, 0.05 * badness(prev));
	return { text: ` [was ${shown(row, prev.value)}${worse ? `, ${row.word ?? "worse"}` : ""}]`, worse };
}

/** For how many changed compiles in a row each told row has been past its spike (measure.mjs inARow), counted on only
 *  while it names the instance it named before (sameInstance). before: { counts, spans } or null. */
export function streakOf(told, before) {
	const kept = {};
	for (const t of told) { const id = rowId(t), s = before?.spans?.[id]; if (before?.counts?.[id] && (!t.span || !s || sameInstance(t.span, s))) kept[id] = before.counts[id]; }
	const counts = inARow(told, kept);
	return { counts, spans: Object.fromEntries(told.filter(t => t.span && counts[rowId(t)]).map(t => [rowId(t), { a: t.span.a, b: t.span.b, of: nameOf(t.span) }])) };
}

/** The frames a told row speaks of: its instances' spans, else its worst frame; null when it names none. */
const framesOf = t => (t.spans?.length ? [Math.min(...t.spans.map(i => i.a)), Math.max(...t.spans.map(i => i.b))] : t.frame != null ? [t.frame, t.frame] : null);
/** The stretch of PER frames a frame lies in, as an answer names it. */
const stretchOf = (f, F) => { const a = Math.floor(f / PER) * PER; return `f${a}-${Math.min(F ?? Infinity, a + PER) - 1}`; };
/** "<kind> xN up to V unit (f0-239: n, ...)" for rows counted, not listed; the stretches in a clip of more than one. */
const counted = (rows, F) => {
	const kinds = new Map();
	for (const r of rows) { const e = kinds.get(kind(r)) ?? kinds.set(kind(r), { n: 0, top: r, at: new Map() }).get(kind(r)); e.n++; if (badness(r) > badness(e.top)) e.top = r; const s = r.frame == null ? "no frame" : stretchOf(r.frame, F); e.at.set(s, (e.at.get(s) ?? 0) + 1); }
	return [...kinds].map(([k, e]) => `${k} x${e.n} up to ${shown(e.top, e.top.value)} ${e.top.unit}${F > PER ? ` (${[...e.at].map(([s, n]) => `${s}: ${n}`).join(", ")})` : ""}`).join(", ");
};

/** The checks block of an answer: { lines, same, told: the record's told lines (the listed rows, and those counted as
 *  unchanged with quiet: true), hushed: those rows }. prevTold: the told rows of the compile this one is compared with
 *  (null at the first); counts: streakOf's counts. at: { diff (span.mjs clipDiff against that compile: a row whose text
 *  is the one it had there and whose frames are byte-equal there for the bodies and props it names is counted in one
 *  line, not listed), frames (the clip's), against (what [was ..] is), unseen (true when that compile is one this writer
 *  was told nothing of, the kept motion's: no row goes untold as "the same"; its words in brackets are said once in the
 *  block), hushed (a call that changed nothing: the rows the last compile counted as unchanged), memo ({ seen: Set, way },
 *  kept up here over a run: the rows an answer has listed, and whether the way to see the others was said: it is said
 *  once), look ([a, b], the first and last frame of a look in a call that changed nothing: the rows no answer has listed
 *  that have a frame there, or name none, are listed after the block, within the bound of trim) }. */
export function checkLines(told, prevTold, counts, at = {}) {
	const { diff = null, frames: F = PER, look = null, against: from = "the previous compile", unseen = false, hushed: before = null, memo = { seen: new Set(), way: false } } = at;
	// the row of the compile before with a row's key; where rows share a key (the place rows of one prop), the one of its frame
	const byKey = list => { const m = new Map(); for (const r of list ?? []) (m.get(r.key) ?? m.set(r.key, []).get(r.key)).push(r); return m; }, now = byKey(told), then = byKey(prevTold);
	const prevOf = t => { const p = then.get(t.key) ?? []; return (p.length === 1 && now.get(t.key).length === 1 ? p[0] : p.find(r => r.frame === t.frame)) ?? null; };
	const prev = !!prevTold, row = told.map(r => counts[rowId(r)]), many = row.filter(k => k > 1);
	const was = told.map(r => (prev ? previous(r, prevOf(r)) : null)), marks = told.map((r, k) => (prev ? against(r, was[k]) : { text: "", worse: false }));
	const same = !unseen && prev && marks.every(m => m.text === " [same]") && told.length === prevTold.length && told.every(t => t.moreText === prevOf(t)?.moreText), worse = marks.filter(m => m.worse).length;
	const quiet = told.map((t, k) => { const f = framesOf(t), p = prevOf(t); return before ? before.includes(t) : !!diff && !!p && marks[k].text === " [same]" && !t.unlisted && rowText(t) === rowText(p) && !!f && allSame(diff, f[0], f[1], [t.who, t.prop, ...t.key.split(/[^A-Za-z0-9_-]+/)].filter(Boolean)); });
	marks.forEach((m, k) => { if (row[k] > 1) m.text = m.text.replace(/\]$/, `; spike ${row[k]} compiles in a row]`); });
	const line = k => `- ${rowText(told[k])}${marks[k].text}`, all = told.map((_, k) => k), listed = all.filter(k => !told[k].unlisted && !quiet[k]), rest = all.filter(k => told[k].unlisted).map(k => told[k]), hushed = all.filter(k => quiet[k]).map(k => told[k]);
	// the rows no answer of the run has listed (past the bound, or counted as unchanged from a compile the writer was not
	// told): a call that only looks, with frames, lists those with a frame from its first to its last, and those that name none
	const id = t => `${t.key}\u0000${rowText(t)}`, hidden = [...rest, ...hushed].filter(t => !memo.seen.has(id(t))), again = hushed.every(t => memo.seen.has(id(t)));
	const met = look ? hidden.filter(t => { const f = framesOf(t); return !f || (f[0] <= look[1] && look[0] <= f[1]); }) : [], more = trim(met, F);
	const looked = met.length ? [`rows no answer has listed, at f${look[0]}-${look[1]}:`, ...met.map(t => `- ${rowText(t)}`), ...(more.length ? [`and ${more.length} more of them: ${counted(more, F)}`] : [])] : [];
	// what is not listed is counted by kind and stretch; the way to see what no answer has listed is said once in a run
	const head = !same && (listed.length || rest.length), tail = [hushed.length ? `as in ${head ? from.replace(/ \(.*\)$/, "") : from}, where what they name is byte-equal, not listed${again ? " again" : ""}: ${counted(hushed, F)}` : "", rest.length ? `and ${rest.length} more row${rest.length === 1 ? "" : "s"} not listed, the least of their kind: ${counted(rest, F)}` : ""].filter(Boolean);
	if (!same && tail.length && hidden.length && !memo.way) { tail.push(`${tail.pop()}; a call that only looks, with frames, lists the rows no answer has listed, from its first to its last frame`); memo.way = true; }
	const lines = !told.length ? [] : same ? [`checks: every number is the same as in ${from}${many.length ? `; ${many.length} past ${many.length === 1 ? "its" : "their"} spike for ${Math.min(...many) === Math.max(...many) ? many[0] : `${Math.min(...many)} to ${Math.max(...many)}`} compiles in a row` : ""}`, ...looked]
		: !head ? [`checks: ${tail[0]}`, ...looked]
			: [`checks, each at its worst frame${prev ? `; [was ..] is ${from}${worse ? `, ${worse} got worse` : ""}` : ""}:`, ...listed.map(line), ...tail, ...looked];
	for (const t of [...(same ? [] : listed.map(k => told[k])), ...met]) memo.seen.add(id(t));
	return { lines, same, hushed, told: [...listed, ...all.filter(k => quiet[k])].map(k => ({ key: told[k].key, line: line(k), was: Boolean(was[k]), worse: marks[k].worse, ...(quiet[k] ? { quiet: true } : {}) })) };
}
