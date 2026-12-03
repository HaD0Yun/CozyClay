// Two answers of the motion tool (compile-tool.mjs) that are not a compile's own lines.
//  - placed: a call that leaves the tool with a scene and no spec yet. The scene is checked as any scene and placed (the
//    engine builds it with every character standing, so a Studio can make its stand-ins: harness.mjs onCompiled with
//    placed: true); no motion is compiled, nothing is told of it, and the run has no compile to install from it.
//  - the report: a call may carry the writer's closing report. It is taken, and the run ends after that call without
//    another model call, when the call compiles, the writer has read a compile before it, and no row of this compile is
//    new or worse than the same difference of the compile before (told.mjs marks): what the report says was read. Else
//    the answer says it was not taken and why, and the run goes on.
//   placedText(n, scene, report, said) -> the answer's text (said: what an edit of the call did, edit.mjs)
//   reportTaken(report, seen, told, prevRows) -> { report?: the text taken, line: "" | why it was not taken }

/** The answer to a call that placed a scene with no spec yet. */
export function placedText(n, scene, report, said = "") {
	const count = (list, word) => `${list?.length ?? 0} ${word}${list?.length === 1 ? "" : "s"}`;
	return [`motion ${n}: scene placed (${count(scene.characters, "character")}, ${count(scene.props, "prop")}), no spec yet: no motion compiled, nothing measured`, said, typeof report === "string" && report.trim() ? "The report was not taken: there is no motion to report on." : ""].filter(Boolean).join("\n");
}

/** What the run record keeps of the report beside its text (harness.mjs). words (a variant whose report rides on the call
 *  with the fields missing and install): the fields of the call whose report was taken (fields.via "report call",
 *  fields.given: those it gave); a field that call left out is read from the report's own line "Missing: ..." or
 *  "Install: no", where its text has one, as before the fields (fields.fromText: those), and is null where it has none:
 *  a field given decides against the text, and nothing the writer did not write is made up. A run that ended on a text
 *  and no such call (fields.via "text"): those lines alone. Other variants: missing from the text's line, as their prompt asks. */
const MISSING = /^\s*Missing:\s*(.+)$/im, INSTALL_NO = /^\s*Install:\s*no\b/im;
export const hasMissingLine = text => typeof text === "string" && MISSING.test(text);
export function fieldsOf(words, reported, text) {
	const line = { missing: text ? (MISSING.exec(text)?.[1]?.trim() ?? null) : null, install: text && INSTALL_NO.test(text) ? false : null };
	if (!words) return { missing: line.missing };
	const given = ["missing", "install"].filter(k => (reported?.[k] ?? null) !== null), fromText = ["missing", "install"].filter(k => !given.includes(k) && line[k] !== null);
	return { missing: reported?.missing ?? line.missing, install: reported?.install ?? line.install, fields: reported ? { via: "report call", given, fromText } : { via: text ? "text" : null, given: fromText } };
}

/** Whether the report a compile carries is taken (file header). told: that compile's told rows ({ was, worse }). */
export function reportTaken(report, seen, told, prevRows) {
	if (typeof report !== "string" || !report.trim()) return { line: "" };
	const moved = prevRows ? (told ?? []).filter(t => !t.was || t.worse).length : (told ?? []).length;
	if (!seen) return { line: "The report was not taken: you have read no compile before this one; the run goes on." };
	if (moved) return { line: `The report was not taken: ${moved} of this compile's rows ${moved === 1 ? "is" : "are"} new or worse than in the compile before; the run goes on.` };
	return { report: report.trim(), line: "" };
}
