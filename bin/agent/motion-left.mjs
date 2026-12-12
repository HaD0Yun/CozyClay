// What a motion writer leaves the next writer of the same motion (motion-run.mjs), kept with its takes as the source's
// left (src/lowvis/studio/install.js source; a take saved with it loads in code that does not read it, which ignores it):
// its report and what it said the engine could not express (the report call's missing field, harness.mjs; not kept a
// second time where the report as kept still has its own Missing line), each cut at LEFT characters with the cut said.
// The rows are not kept: the next writer's tool compiles the kept motion and tells them against it (the kernel tool, cc-told compile_tool.rs
// baseline). A take saved before keeps what it left then (a design, a report with its Missing line): it is told as it was kept.
import { toldRead } from "./motion-engine.mjs";

const LEFT = 1200;
const fit = (text, room) => (text.length <= room ? text : `${text.slice(0, room).trim()} [cut: ${text.length - room} more characters not kept]`.trim());
const cut = text => (typeof text !== "string" || !text.trim() ? null : fit(text.trim(), LEFT));

/** Whether a report has its own line "Missing: ..." (the kernel's `told.hasMissingLine`). */
export const hasMissingLine = async text => typeof text === "string" && (await toldRead("told.hasMissingLine", { text })).has;

/** A promise of { report?, missing? } of a writer's run record, or null when it left neither. */
export const leftOf = async record => { const report = cut(record?.report), missing = (await hasMissingLine(report)) ? null : cut(record?.missing); return report || missing ? { ...(report ? { report } : {}), ...(missing ? { missing } : {}) } : null; };

/** The request's paragraph of what the writer before left (leftOf), or "" when it left nothing. */
export const leftText = left => (!left ? "" : [`What the writer of that motion wrote (of the motion as it made it; anything changed since is not in it):`, left.design ? `its design: ${left.design}` : "", left.report ? `its report: ${left.report}` : "", left.missing ? `what it said the engine could not express: ${left.missing}` : ""].filter(Boolean).join("\n"));
