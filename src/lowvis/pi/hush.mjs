// What a compile's answer would say again unchanged (compile-tool.mjs): the blocks the tool recomputes on every call
// (repeat, carried, travel, air, legs, lines, the state table, the image captions). An entry of a block (a line with the
// indented lines under it) byte-equal to one the answer to the compile before had in that block is not told again: a
// mark names it by its label (its first line up to the colon; a table row: its frame) and the call whose answer told
// it whole, one mark per such call. So a mark never stands for a line that changed, and every line it stands for is
// found by its name. A first telling and an entry that changed are told whole, with the block's title; a block whose
// marks would be no shorter is told whole. A caption is replaced in place (its image keeps its number).
//   const hush = createHush();  const { blocks, saved } = hush.tell(n, blocks)   (blocks: the lines to print, per block)
//   blocks: [{ key, lines, head? (the title lines), label? (entry -> its name; "" for a block of one line), caption?, keep? (no lines: the block's last telling stands) }]
//   saved: { lines, chars }: what this answer did not repeat
const entriesOf = lines => lines.reduce((out, line) => { if (out.length && /^\s/.test(line)) out[out.length - 1] += `\n${line}`; else out.push(line); return out; }, []);
const labelOf = entry => entry.split("\n")[0].replace(/^- /, "").split(":")[0].trim();
const lineCount = list => list.reduce((n, text) => n + text.split("\n").length, 0);

export function createHush() {
	let before = new Map(); // key -> { title, told: Map(entry -> the call whose answer told it whole) }
	function tell(n, blocks) {
		const outs = [], next = new Map(), saved = { lines: 0, chars: 0 };
		for (const { key, lines, head = 0, label = labelOf, caption = false, keep = false } of blocks) {
			const out = [];
			outs.push(out);
			if (!lines.length) { if (keep && before.has(key)) next.set(key, before.get(key)); continue; } // keep: an answer without it (no sheet) leaves what was told as it was

			const had = before.get(key), title = lines.slice(0, head), entries = caption ? lines : entriesOf(lines.slice(head)), told = new Map();
			next.set(key, { title: title.join("\n"), told });
			if (caption) { // one caption per image: replaced where it is
				for (const line of entries) {
					const at = had?.told.get(line), mark = at === undefined ? line : `${line.split(":")[0]}: as in the answer to motion ${at}`;
					if (mark.length < line.length) { saved.lines++; saved.chars += line.length - mark.length; told.set(line, at); out.push(mark); } else { told.set(line, n); out.push(line); }
				}
				continue;
			}
			const from = new Map(), fresh = entries.filter(entry => !had?.told.has(entry)); // from: call -> the labels of the entries its answer told
			for (const entry of entries) if (had?.told.has(entry)) from.set(had.told.get(entry), [...(from.get(had.told.get(entry)) ?? []), label(entry)]);
			const marks = [...from].sort(([a], [b]) => a - b).map(([at, labels]) => `(${key} as in the answer to motion ${at}${labels.some(Boolean) ? `: ${labels.join("; ")}` : ""})`);
			const shown = [...(fresh.length || title.join("\n") !== had?.title ? title : []), ...fresh, ...marks], chars = lines.join("\n").length - shown.join("\n").length;
			if (!marks.length || chars <= 0) { out.push(...lines); entries.forEach(entry => told.set(entry, n)); continue; } // nothing to leave out, or the marks would be no shorter: told whole
			entries.forEach(entry => told.set(entry, had.told.get(entry) ?? n));
			saved.lines += lineCount(lines) - lineCount(fresh) - (shown.length - fresh.length - marks.length); saved.chars += chars;
			out.push(...shown);
		}
		before = next;
		return { blocks: outs, saved };
	}
	return { tell };
}
