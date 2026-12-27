import { randomBytes } from "node:crypto";

// Return literal context for a correction without guessing what to change.
// A long, single-line script must not turn a typo into a full source read.
function excerpt(source, at, length) {
	return JSON.stringify(source.slice(Math.max(0, at - 40), at + Math.min(length, 64) + 40));
}

function nearest(source, find) {
	const sample = find.slice(0, 160);
	const anchors = sample.match(/[\p{L}\p{N}_$]{3,}/gu) ?? [];
	for (const anchor of [...new Set(anchors)].sort((a, b) => b.length - a.length).slice(0, 5)) {
		const at = source.indexOf(anchor);
		if (at !== -1) return " Nearby source: " + excerpt(source, at, anchor.length);
	}
	return "";
}

// Resolve all literal matches against the same revision. An earlier substitution
// cannot change which piece of code a later substitution will edit.
export function replaceSource(source, edits) {
	const spans = [], errors = [], missed = [];
	for (const [index, edit] of edits.entries()) {
		const [find, replace] = Array.isArray(edit) ? edit : [edit.find, edit.replace];
		if (Array.isArray(edit) && edit.length !== 2) throw new Error("Expected [find, replace].");
		if (!find || typeof find !== "string" || typeof replace !== "string") throw new Error("Supply a non-empty find string and a replace string.");
		const start = source.indexOf(find);
		const second = start < 0 ? -1 : source.indexOf(find, start + 1);
		if (start < 0 || second >= 0) {
			const hint = start < 0 ? "missing." + nearest(source, find) :
				"ambiguous. Include more context: " + excerpt(source, start, find.length) + " or " + excerpt(source, second, find.length);
			missed.push(index);
			errors.push("Edit " + (index + 1) + ": expected one exact match, " + hint);
			if (errors.length === 3) break;
		} else {
			spans.push({ start, end: start + find.length, replace, index });
		}
	}
	if (errors.length) {
		const error = new Error("No edits applied. " + errors.join("\n").slice(0, 1200));
		if (missed.length < 3 && spans.length) error.missed = missed;
		throw error;
	}
	spans.sort((a, b) => a.start - b.start);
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

// Hold at most one failed batch in its originating connection. Recheck every
// literal on retry, including overlaps between the repaired and retained edits.
export function createEditSession() {
	let pending;
	const token = () => randomBytes(6).toString("hex");
	// A module that did not load is kept too: its author corrects that version instead of writing it again.
	prepare.keep = (revision, source, error) => {
		pending = { revision, token: token(), source };
		error.message += '\nYour version is kept. Send scene_edit with revision:"' + revision.slice(0, 8) + '", retry:"' + pending.token +
			'" and only the edits that correct it. They apply to your version.';
		return error;
	};
	return prepare;
	function prepare({ source, revision }, args) {
		let edits = args.edits ?? [args];
		if (args.retry !== undefined) {
			if (!pending || args.retry !== pending.token || pending.revision !== revision) {
				throw new Error("Expired edit retry. Send the full batch against the current revision.");
			}
			if (pending.source !== undefined) {
				const corrected = replaceSource(pending.source, edits);
				pending = undefined;
				return { source: corrected, edits };
			}
			if (!args.edits || edits.length !== pending.missed.length) {
				throw new Error("Retry needs exactly " + pending.missed.length + " corrected edits.");
			}
			const repaired = pending.edits.slice();
			pending.missed.forEach((index, i) => { repaired[index] = edits[i]; });
			edits = repaired;
		}
		pending = undefined;
		try { return { source: replaceSource(source, edits), edits }; }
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
