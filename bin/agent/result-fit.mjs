// A tool result past the character limit for one result, made to fit as JSON that still parses: the longest lists lose
// their last items, and the result says which lists, how many items each kept of how many, and how to ask for the rest.
// (Before this the text was cut at the limit in the middle of the JSON.) A result that no list shortens enough keeps
// its opening as a string beside the same note.
const isRecord = value => value !== null && typeof value === "object" && !Array.isArray(value);
const HOW = "Ask for less per call: narrow the read (ids, select, fields, a region, since), page it (cursor), or read it inside a script and return what you need.";

/** The longest list (by its JSON characters) anywhere in `value`: { holder, key, path, chars }. */
function longestList(value) {
	let best = null;
	const visit = (node, holder, key, path) => {
		if (Array.isArray(node)) {
			const chars = JSON.stringify(node).length;
			if (node.length && holder && (!best || chars > best.chars)) best = { holder, key, path, chars };
			node.forEach((item, i) => visit(item, node, i, `${path}[${i}]`));
		} else if (isRecord(node)) for (const [k, child] of Object.entries(node)) visit(child, node, k, path ? `${path}.${k}` : k);
	};
	visit(value, null, null, "");
	return best;
}

/** `details` as JSON text of at most `limit` characters, valid JSON either way. */
export function fittedResultText(details, limit) {
	const text = JSON.stringify(details ?? null);
	if (text.length <= limit) return text;
	const wrapped = { result: JSON.parse(text) }, cuts = new Map(), told = { chars: text.length, limit };
	// the note rides in the result itself; a result that has a `cut` of its own keeps it, under `result`
	const fitted = () => { const value = wrapped.result, note = { ...told, lists: [...cuts.values()], how: HOW }; return JSON.stringify(isRecord(value) && !Object.hasOwn(value, "cut") ? { ...value, cut: note } : { result: value, cut: note }); };
	for (let round = 0; round < 64; round += 1) {
		const over = fitted().length - limit;
		if (over <= 0) return fitted();
		const found = longestList(wrapped);
		if (!found) break;
		const list = found.holder[found.key];
		let drop = 0, freed = 0;
		while (drop < list.length && freed < over + 80) { freed += JSON.stringify(list[list.length - 1 - drop]).length + 1; drop += 1; }
		const path = found.path.replace(/^result\.?/, "") || "(the result)";
		cuts.set(path, { list: path, kept: list.length - drop, of: cuts.get(path)?.of ?? list.length });
		found.holder[found.key] = list.slice(0, list.length - drop);
	}
	// no list to shorten, or not enough of them: the opening of the text as it was, as a string that fits
	const opening = size => JSON.stringify({ cut: { ...told, how: HOW }, opening: text.slice(0, size) });
	let size = limit;
	while (size > 0 && opening(size).length > limit) size = Math.floor(size * 0.9);
	return opening(size);
}
