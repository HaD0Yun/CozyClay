import { randomBytes } from "node:crypto";

// Return literal context for a correction without guessing what to change.
// A long, single-line script must not turn a typo into a full source read.
function excerpt(source, at, length) {
	return JSON.stringify(source.slice(Math.max(0, at - 40), at + Math.min(length, 120) + 40));
}

// The longest piece of the wanted text that the source does hold shows where it was meant.
function nearest(source, find) {
	const sample = find.slice(0, 160);
	let from = 0, length = 0;
	for (let i = 0; i + length < sample.length; i++) {
		while (i + length < sample.length && source.includes(sample.slice(i, i + length + 1))) { from = i; length++; }
	}
	return length < 3 ? "" : " Nearby source: " + excerpt(source, Math.max(0, source.indexOf(sample.slice(from, from + length)) - from), find.length);
}

const pair = edit => Array.isArray(edit) ? edit : [edit.find, edit.replace];
// Entries that replace a text by itself, counted from 1 as the refusals count them.
export const withoutEffect = (edits = []) => edits.flatMap((edit, i) => pair(edit)[0] === pair(edit)[1] ? [i + 1] : []);

// Neighbours may quote the same unchanged text between them. It is refused as soon as one of them changes that text.
function shareContext(left, right) {
	if (left.start >= right.start || left.end >= right.end) return false;
	const shared = right.find.slice(0, left.end - right.start);
	if (!left.replace.endsWith(shared) || !right.replace.startsWith(shared)) return false;
	left.end = right.start;
	left.replace = left.replace.slice(0, -shared.length);
	return true;
}

function substitute(source, spans) {
	spans.sort((a, b) => a.start - b.start || a.end - b.end);
	let cursor = 0;
	const parts = [];
	for (const [i, span] of spans.entries()) {
		const next = spans[i + 1];
		if (next && next.start < span.end && !shareContext(span, next)) {
			throw new Error("Edit " + (next.index + 1) + " overlaps another replacement. Combine them in one edit.");
		}
		parts.push(source.slice(cursor, span.start), span.replace);
		cursor = span.end;
	}
	parts.push(source.slice(cursor));
	return parts.join("");
}

// Resolve all literal matches against the same revision. An earlier substitution cannot change which piece of code a
// later one will edit. Only text that revision does not hold at all is looked for in what the other edits wrote.
export function replaceSource(source, edits) {
	const spans = [], errors = [], written = [];
	// Only the three that are told get their hint worked out: looking for the nearest text in a large file takes time.
	const refuse = (index, text, find, start, second) => errors.push({ index, text: () => "Edit " + (index + 1) + ": expected one exact match, " +
		(start < 0 ? "missing." + nearest(source, find) :
			"ambiguous. Include more context: " + excerpt(text, start, find.length) + " or " + excerpt(text, second, find.length)) });
	for (const [index, edit] of edits.entries()) {
		const [find, replace] = pair(edit);
		if (Array.isArray(edit) && edit.length !== 2) throw new Error("Expected [find, replace].");
		if (!find || typeof find !== "string" || typeof replace !== "string") throw new Error("Supply a non-empty find string and a replace string.");
		// Text replaced by itself asks for nothing, wherever it is.
		if (find === replace) continue;
		const start = source.indexOf(find), second = start < 0 ? -1 : source.indexOf(find, start + 1);
		if (start < 0) written.push({ index, find, replace });
		else if (second >= 0) refuse(index, source, find, start, second);
		else spans.push({ start, end: start + find.length, find, replace, index });
	}
	const found = spans.length;
	let result;
	if (!errors.length || written.length) {
		try { result = substitute(source, spans); }
		catch (error) { if (!errors.length && !written.length) throw error; }
	}
	for (const { index, find, replace } of written) {
		const start = result === undefined ? -1 : result.indexOf(find), second = start < 0 ? -1 : result.indexOf(find, start + 1);
		if (start < 0 || second >= 0) refuse(index, result, find, start, second);
		else result = result.slice(0, start) + replace + result.slice(start + find.length);
	}
	if (errors.length) {
		errors.sort((a, b) => a.index - b.index).splice(3);
		const error = new Error("No edits applied. " + errors.map(entry => entry.text()).join("\n").slice(0, 1200));
		if (errors.length < 3 && found) error.missed = errors.map(entry => entry.index);
		throw error;
	}
	return result;
}

// Hold at most one failed batch in its originating connection. Recheck every
// literal on retry, including overlaps between the repaired and retained edits.
export function createEditSession() {
	let pending, last;
	const token = () => randomBytes(6).toString("hex");
	// A module that did not load is kept too: its author corrects that version instead of writing it again.
	prepare.keep = (revision, source, error) => {
		pending = { revision, token: token(), source, ...(last?.result === source && { base: last.source, edits: last.edits }) };
		error.message += '\nYour version is kept. Send scene_edit with retry:"' + pending.token +
			'" and only the edits that correct it. They apply to your version.';
		return error;
	};
	return prepare;
	function apply(source, edits) {
		last = { source, edits: structuredClone(edits), result: replaceSource(source, edits) };
		return { source: last.result, edits };
	}
	// An edit of the kept version that quotes the text an edit before it replaced is that edit, put right.
	function correct(edits) {
		const { source, base, edits: before = [] } = pending;
		const again = new Map(edits.filter(edit => !source.includes(pair(edit)[0]) && before.some(old => pair(old)[0] === pair(edit)[0]))
			.map(edit => [pair(edit)[0], edit]));
		if (!again.size) return apply(source, edits);
		const put = apply(base, before.map(old => again.get(pair(old)[0]) ?? old)), rest = edits.filter(edit => again.get(pair(edit)[0]) !== edit);
		return rest.length ? apply(put.source, rest) : put;
	}
	function prepare({ source, revision }, args) {
		let edits = args.edits ?? [args];
		if (args.retry !== undefined) {
			if (!pending || args.retry !== pending.token || pending.revision !== revision) {
				throw new Error("Expired edit retry. Send the full batch against the current revision.");
			}
			if (pending.source !== undefined) {
				const corrected = correct(edits);
				pending = undefined;
				return corrected;
			}
			if (!args.edits || edits.length !== pending.missed.length) {
				throw new Error("Retry needs exactly " + pending.missed.length + " corrected edits.");
			}
			const repaired = pending.edits.slice();
			pending.missed.forEach((index, i) => { repaired[index] = edits[i]; });
			edits = repaired;
		}
		pending = undefined;
		try { return apply(source, edits); }
		catch (error) {
			if (error.missed && JSON.stringify(edits).length <= 1024 * 1024) {
				const numbers = error.missed.map(i => i + 1).join(", ");
				pending = { revision, token: token(), edits: structuredClone(edits), missed: error.missed.slice() };
				error.message += '\nSame revision. Send retry:"' + pending.token + '" and edits for ONLY ' + numbers +
					" in that order. All other matches will be rechecked.";
			}
			throw error;
		}
	}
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
