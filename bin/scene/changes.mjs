// Resolve all literal matches against the same revision. An earlier substitution
// cannot change which piece of code a later substitution will edit.
export function replaceSource(source, edits) {
	const spans = edits.map(({ find, replace }, index) => {
		if (!find || typeof find !== "string" || typeof replace !== "string") throw new Error("Supply a non-empty find string and a replace string.");
		const start = source.indexOf(find);
		if (start < 0 || source.indexOf(find, start + 1) !== -1) {
			throw new Error("Edit " + (index + 1) + ": expected one exact match. Read the source and include more context.");
		}
		return { start, end: start + find.length, replace, index };
	}).sort((a, b) => a.start - b.start);
	let cursor = 0;
	const parts = [];
	for (const { start, end, replace, index } of spans) {
		if (start < cursor) throw new Error("Edit " + (index + 1) + " overlaps another replacement. Combine them in one edit.");
		parts.push(source.slice(cursor, start), replace);
		cursor = end;
	}
	parts.push(source.slice(cursor));
	return parts.join("");
}

// A small read should not send the surrounding geometry buffers or shaders
// back to the model. Preserve the exact text (including CRLF) for scene_edit.
export function readExcerpt({ source, revision }, find, context = 2) {
	const matches = [];
	const budget = 16384;
	let cursor = 0, length = 0, line = 1;
	while (cursor < source.length) {
		const at = source.indexOf(find, cursor);
		if (at < 0) break;
		let start = at, end = at + find.length - 1;
		for (let i = 0; i <= context; i++) {
			if (start > 0) start = source.lastIndexOf("\n", start - 1) + 1;
			if (end < source.length) {
				const next = source.indexOf("\n", end);
				end = next < 0 ? source.length : next + 1;
			}
			if (i < context && start > 0) start--;
		}
		start = Math.max(start, cursor);
		if (matches.length >= 12 || (length && length + end - start > budget)) return { revision, matches, truncated: true };
		// Even the first line can be a multi-megabyte array. Keep the match
		// and enough context to edit it without returning the whole module.
		const clipped = end - start > budget;
		if (clipped) {
			start = Math.max(start, Math.min(end - budget, at - Math.max(0, Math.floor((budget - find.length) / 2))));
			end = start + budget;
		}
		for (let i = cursor; i < start; i++) if (source[i] === "\n") line++;
		matches.push({ line, source: source.slice(start, end) });
		if (clipped) return { revision, matches, truncated: true };
		length += end - start;
		for (let i = start; i < end; i++) if (source[i] === "\n") line++;
		cursor = end;
	}
	return { revision, matches, truncated: false };
}
