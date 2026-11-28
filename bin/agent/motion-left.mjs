// What a motion writer leaves the next writer of the same motion (motion-run.mjs), kept with its takes as the source's
// left (src/lowvis/studio/install.js source; a take saved with it loads in code that does not read it, which ignores it):
// its design note and its report (the Missing line in it), each cut at LEFT characters with the cut said. The rows are
// not kept: the next writer's tool compiles the kept motion and tells them against it (compile-tool.mjs baseline).
const LEFT = 1200;
const fit = (text, room) => (text.length <= room ? text : `${text.slice(0, room).trim()} [cut: ${text.length - room} more characters not kept]`.trim());
// a report's Missing and Install lines (prompt.mjs) stay whole while they fit LEFT: the cut takes the text before them first
const cut = (text, keep = null) => {
	if (typeof text !== "string" || !text.trim()) return null;
	const tail = keep ? text.match(keep)?.[0] ?? "" : "", body = text.slice(0, text.length - tail.length).trim();
	return [fit(body, Math.max(0, LEFT - tail.length)), fit(tail.trim(), LEFT)].filter(Boolean).join("\n");
};
const LINES = /\n\s*(?:Install:\s*no\b[^\n]*\n\s*)?Missing:[^\n]*\s*$/i;

/** { design?, report? } of a writer's run record, or null when it wrote neither. */
export const leftOf = record => { const design = cut(record?.design), report = cut(record?.report, LINES); return design || report ? { ...(design ? { design } : {}), ...(report ? { report } : {}) } : null; };

/** The request's paragraph of what the writer before left (leftOf), or "" when it left nothing. */
export const leftText = left => (!left ? "" : [`What the writer of that motion wrote (of the motion as it made it; anything changed since is not in it):`, left.design ? `its design: ${left.design}` : "", left.report ? `its report: ${left.report}` : ""].filter(Boolean).join("\n"));
