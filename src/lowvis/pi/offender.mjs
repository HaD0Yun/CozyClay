// Building one spec into a validated clip, and the search for the action behind an engine error (compile-tool.mjs).
import { serializeClip, validateClip } from "../clip.js";
import { buildClip } from "../engine-simple/engine.js";

/** Builds and validates. Returns { clip, aux, parsed, valid, buildMs } or { error, where }. */
export function compile(spec, def, name) {
	try {
		const t0 = performance.now(), { clip, aux } = buildClip(structuredClone({ ...spec, demo: name }), def), buildMs = Math.round((performance.now() - t0) * 10) / 10;
		const parsed = JSON.parse(serializeClip(clip)), valid = validateClip(parsed);
		return valid.ok ? { clip, aux, parsed, valid, buildMs } : { error: `the clip is not valid: ${valid.errors.join("; ")}` };
	} catch (error) {
		const at = /\(?([^()\s]*\/src\/lowvis\/[^()\s]+:\d+):\d+\)?/.exec(String(error?.stack ?? ""))?.[1]?.split("/src/lowvis/")[1];
		return { error: String(error?.message ?? error), where: at ? `src/lowvis/${at}` : undefined };
	}
}

const SEARCH_MS = 3000, SEARCH_BUILDS = 60; // the offender search's limits: wall time and builds
/** The likely cause of an engine error: the action without which the spec compiles, or, when no single action is
 *  the cause, the first action in frame order whose arrival breaks the build. failed: that compile ({ error, where });
 *  the actions the error names (its frame, its verb, the file it was thrown in) are tried first, and after the first
 *  found only those; the search stops at SEARCH_MS or SEARCH_BUILDS; while nothing is found it leaves the other actions
 *  untried early enough to keep the builds the frame-order search needs, and the answer says what it did not try. */
export function offender(spec, def, name, failed) {
	const t0 = performance.now(), clock = { builds: 0, last: 0 }; if (!failed) { failed = compile(spec, def, name); clock.builds++; clock.last = performance.now() - t0; } // a build made here counts against the limit
	const all = Object.entries(spec).flatMap(([key, acts]) => Array.isArray(acts) ? acts.map((a, i) => ({ key, i, a })) : []);
	const show = e => `${e.key}[${e.i}] = ${JSON.stringify(e.a)}`, only = list => { const s = { ...spec }; for (const key of new Set(all.map(e => e.key))) s[key] = list.filter(e => e.key === key).map(e => e.a); return s; };
	const text = String(failed.error ?? ""), words = new Set(text.toLowerCase().match(/[a-z_][\w-]*/g) ?? []), frames = new Set([...text.matchAll(/\bframe (\d+)/g)].map(m => Number(m[1])));
	const file = (failed.where ?? "").split("/").pop().replace(/\.\w+:\d+$/, "").toLowerCase().split(/[-_.]/), verb = e => String(e.a?.[1] ?? "").toLowerCase();
	const named = e => (frames.has(e.a?.[0]) ? 4 : 0) + (verb(e) && words.has(verb(e)) ? 2 : 0) + (verb(e) && file.includes(verb(e)) ? 1 : 0);
	const ranked = all.map((e, n) => ({ e, n, s: named(e), k: words.has(e.key.toLowerCase()) ? 1 : 0 })).sort((x, y) => y.s - x.s || y.k - x.k || x.n - y.n);
	const order = all.slice().sort((x, y) => x.a[0] - y.a[0]), reserve = Math.ceil(Math.log2(order.length + 1)) + (ranked[0]?.s ? 3 : 1); // the frame-order search's builds: the scene alone, the halvings, and its two tries beside the action the error names most
	const fails = s => { const t = performance.now(), r = compile(s, def, name).error; clock.builds++; clock.last = performance.now() - t; return !!r; };
	const room = (builds = 0) => clock.builds + 1 + builds <= SEARCH_BUILDS && performance.now() - t0 + clock.last * (1 + builds) <= SEARCH_MS;
	const single = [];
	let tried = 0, cut = false;
	for (const r of ranked) {
		const { e, s } = r;
		if (single.length >= 3 || (single.length && s < single[0].s)) break; // after one is found, only the actions the error names as much
		if (!room(single.length || (!tried && s) ? 0 : reserve)) { cut = true; break; } // the action the error names most is tried before room is kept for the frame-order search
		tried++;
		if (!fails(only(all.filter(o => o !== e)))) single.push(r);
	}
	const limit = `its limit (${SEARCH_MS / 1000} s or ${SEARCH_BUILDS} builds)`, rest = said => tried < all.length ? `; the spec was built without each of ${tried} of the ${all.length} actions${!cut && ranked[tried - 1].s ? ", those the error's text or file names first" : ""}; the other ${all.length - tried} were not tried${cut ? `, to keep the search within ${said ? "its limit" : limit}` : ""}` : "";
	if (single.length) return `offending action (the spec compiles without it): ${single.map(r => show(r.e)).join(" | ")}${rest(false)}`;
	if (!room()) return `offending action: not found; the search stopped at ${limit} before the frame-order search${rest(true)}`;
	if (fails(only([]))) return "offending action: none; the scene alone does not compile";
	// the frame-order search: the first lo actions compile, the first hi do not; it tries first just after and just before the action the error names most
	const at = ranked[0]?.s ? order.indexOf(ranked[0].e) : -1, first = at < 0 ? [] : [at + 1, at];
	let lo = 0, hi = order.length;
	while (hi - lo > 1 && room()) { while (first.length && !(first[0] > lo && first[0] < hi)) first.shift(); const mid = first.length ? first.shift() : (lo + hi) >> 1; if (fails(only(order.slice(0, mid)))) hi = mid; else lo = mid; }
	if (hi - lo > 1) return `offending action: not found; in frame order the first ${lo} actions compile and the first ${hi} do not; the search stopped at ${limit} before it told which of ${show(order[lo])} to ${show(order[hi - 1])} breaks the build${rest(true)}`;
	return `first offending action in frame order (the actions before it compile; later ones may fail the same way): ${show(order[hi - 1])}${rest(false)}`;
}
