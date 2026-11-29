// Which Studio objects the motion writer is given whole (scene.js studioScene). A scene line holds a count of objects
// of each class; when the Studio has more, some are given whatever the count: what a take moves, what the scene of a
// motion that plays holds, and what the request names (an object's Studio id, the id the writer knows it by, or its
// name, as a whole word of the user's words or the Studio agent's note). The count is then filled by general measures:
// what stands nearest to a character, then the order of creation. The rest is told by id (scene.left), never dropped
// without a word. Browser-safe and node-safe.
const finite = (v, fallback = 0) => (Number.isFinite(v) ? v : fallback);
// a mention is whole when no letter, digit, "_" or "-" stands against it ("cube" is not named by "cube-2")
const inWord = c => c !== undefined && /[\p{L}\p{N}_-]/u.test(c);

/** A test of whether the texts name a string as a whole word (case ignored; under 2 characters never). */
export function namer(texts) {
	const text = (texts ?? []).filter(t => typeof t === "string" && t).join("\n").toLowerCase();
	return value => {
		const s = String(value ?? "").trim().toLowerCase();
		if (!text || s.length < 2) return false;
		for (let i = text.indexOf(s); i >= 0; i = text.indexOf(s, i + 1)) if (!inWord(text[i - 1]) && !inWord(text[i + s.length])) return true;
		return false;
	};
}

/**
 * The candidates chosen, per class: Set of rows. A class within max is chosen whole. Past it: every row first(row) is
 * true for, then the others up to max in all, by the distance of the row's place to the nearest character (XZ; 0 with
 * none), then by index. candidates: [{ row, cls, index }]; max: the count of each class.
 */
export function choose(candidates, { first, characters, max }) {
	const away = row => (characters.length ? Math.min(...characters.map(c => Math.hypot(finite(row.x) - c.at[0], finite(row.z) - c.at[1]))) : 0);
	const chosen = new Set();
	for (const cls of new Set(candidates.map(c => c.cls))) {
		const list = candidates.filter(c => c.cls === cls);
		if (list.length <= max) { for (const c of list) chosen.add(c.row); continue; }
		const keyed = list.map(c => ({ ...c, r: first(c.row) ? 0 : 1, d: away(c.row) })).sort((a, b) => a.r - b.r || a.d - b.d || a.index - b.index);
		for (const [k, c] of keyed.entries()) if (c.r === 0 || k < max) chosen.add(c.row);
	}
	return chosen;
}
