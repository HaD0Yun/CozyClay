// The host's side of a whole recipe in a human project on the scene kernel (CONTRACT-HUMAN.md 13): the kernel asks
// (`prepare`) for each thing a script declares with sculpt(...) or edits(...), and this file answers with the
// Studio's own recipe functions, as the Studio's object tool runs them (src/commands/object-sculpt.js): the recipe as
// the Studio stores it, its footprint and height, the parts it left out and the tool's own summary with its box check
// (src/sculpt-report.js). No size is made here: every number comes from the Studio's functions.
//
// It also holds what the Studio's agent reads of that tool, taken from the Studio's own texts at run time and changed
// only where a tool name or a way of calling differs on the kernel (root rule 2: no advice of its own), and where a
// sentence would claim what the kernel arm does not do (rule 7: no close-up picture is drawn here).
import { readFile } from "node:fs/promises";
import { GUIDES } from "./studio-guides.mjs";

let studio = null;
const load = () => (studio ??= Promise.all([
	import("../../src/sculpt-recipe-partial.js"),
	import("../../src/sculpt-recipe.js"),
	import("../../src/sculpt-report.js"),
	import("../../src/sculpt-shape-examples.js"),
]).then(([partial, whole, report, examples]) => ({ keep: partial.normalizeSculptRecipeKeeping, patch: partial.patchSculptRecipeKeeping, stand: whole.sculptStandingBox, expand: whole.expandSculptParts, report: report.sculptBuildReport, example: examples.sculptRefusalExample })));

/** Whether a need of the kernel's `prepare` is a whole recipe (sculpt / edits), not parts the script wrote. */
export const isSculptNeed = need => typeof need?.recipe?.sculpt === "string";

/**
 * A recipe or edits text as the Studio's tool takes them: JSON, or the same written as a JavaScript object literal
 * (names without quotes, a comma before a closing bracket), as the tool's own example is written.
 */
export function readRecipeText(text) {
	try { return { value: JSON.parse(text) }; } catch (first) {
		const out = [];
		let i = 0;
		while (i < text.length) {
			const c = text[i];
			if (c === '"' || c === "'") {
				let j = i + 1, body = "";
				while (j < text.length && text[j] !== c) { if (text[j] === "\\") { body += text[j] + (text[j + 1] ?? ""); j += 2; continue; } body += text[j]; j++; }
				if (j >= text.length) return { error: `a text in it is not closed (${first.message})` };
				out.push(c === '"' ? `"${body}"` : JSON.stringify(body.replace(/\\'/g, "'")));
				i = j + 1;
				continue;
			}
			const name = /^[A-Za-z_$][\w$]*/.exec(text.slice(i));
			if (name && !["true", "false", "null"].includes(name[0]) && /^\s*:/.test(text.slice(i + name[0].length))) { out.push(JSON.stringify(name[0])); i += name[0].length; continue; }
			if (c === ",") { const rest = /^,\s*([}\]])/.exec(text.slice(i)); if (rest) { i += rest[0].length - 1; continue; } }
			out.push(c);
			i++;
		}
		try { return { value: JSON.parse(out.join("")) }; } catch { return { error: `it is not JSON (${first.message})` }; }
	}
}

const refusedText = (r, what, example) => {
	// object-sculpt.js: the head names one refusal, the rest follow
	const others = (r.skipped ?? []).filter(item => item.error !== r.error).slice(0, 6).map(item => item.error).join(" | ");
	const more = !others ? "" : (r.allRefused ? ` Every ${what} was refused; the others: ${others}` : ` Also refused: ${others}`).slice(0, 900);
	return `Recipe refused at ${r.error}${example(r.example)}${more}`;
};

/**
 * The Studio's answer to one whole-recipe need: { recipe, footprint, height, skipped?, said, key } or { error, key }.
 * said: object-sculpt.js's summary of a new sculpt or a patch, without the name and id the kernel says itself.
 */
export async function prepareSculpt(need) {
	const { keep, patch, stand, expand, report, example } = await load();
	const { sculpt, edits = [], key } = need.recipe;
	const read = readRecipeText(sculpt);
	if (read.error) return { key, error: `sculpt's recipe: ${read.error}` };
	const input = Array.isArray(read.value) ? { version: 1, parts: read.value } : read.value;
	let r = keep(input);
	if (!r.ok) return { key, error: refusedText(r, "part", example) };
	let skipped = r.skipped ?? [], reads = [...(r.read ?? [])], changed = null;
	for (const text of edits) {
		const list = readRecipeText(text);
		if (list.error) return { key, error: `edits: ${list.error}` };
		if (!Array.isArray(list.value) || !list.value.length) return { key, error: "edits is a list of 1 to 48 edits [{ set: partId, ...fields } | { add: part } | { remove: partId }]" };
		const p = patch(r.recipe, list.value);
		if (!p.ok) return { key, error: refusedText(p, "edit", example) };
		skipped = p.skipped ?? [];
		reads = [...reads, ...(p.read ?? [])];
		changed = p.changed ?? [];
		r = p;
	}
	const recipe = r.recipe, size = stand(recipe), parts = expand(recipe).length;
	const left = skipped.length ? ` Left out ${skipped.length} ${changed ? "edits" : "parts"}: ${skipped.map(item => item.id ?? `#${item.index ?? "?"}`).slice(0, 6).join(", ")}.` : "";
	const patched = changed && `${changed.slice(0, 4).join(", ")}${changed.length > 4 ? ` +${changed.length - 4}` : ""}`;
	const head = `${changed ? `Patched ${patched}` : "Sculpted"}: ${parts} parts, ${size.footprint.width} × ${size.footprint.depth} m, ${size.height} m tall.${left}`;
	const said = `${head} ${report(recipe, 239 - head.length)}${reads.length ? ` Read: ${reads.join("; ")}` : ""}`;
	return { key, recipe, ...size, said, ...(skipped.length ? { skipped: skipped.map(item => ({ id: item.id ?? null, error: item.error })) } : {}) };
}

// [from, to]: each found once in the Studio's text, or the text changed under it and this throws at first use
const swap = (text, edits, what) => edits.reduce((out, [from, to]) => {
	if (!out.includes(from)) throw new Error(`human-kernel-shapes: the ${what} no longer has ${JSON.stringify(from)}`);
	return out.replace(from, to);
}, text);

// The build guide (studio-guides.mjs GUIDES.build) with the kernel's way of calling; the close-up picture is not
// drawn on the kernel arm, so the sentence on it says only what is (rule 7).
const GUIDE_EDITS = [
	["Build it as ONE object.sculpt recipe", "Build it as ONE sculpt() recipe"],
	["Call object.sculpt with run_action, directly or in a script, several kinds in one turn: each call carries a box check and a close-up picture (three views beside a figure of a scale-1 character; a script returns 8 at most).", "Call sculpt() in an eval, several kinds in one turn: each carries a box check."],
	["with object.sculpt { id, edits } instead of resending the whole recipe", "with name | edits('[...]') instead of resending the whole recipe"],
	["Place the rest with ONE object.duplicate { objectId, copies: [{ x, z, rot, scale }] } per kind", "Place the rest as copies, each by its own name, copy = sculpt(name, at=(x, z), turn=deg, scale=s), per kind"],
];
export const BUILD_GUIDE = swap(GUIDES.build, GUIDE_EDITS, "build guide");

// The tool's own description (src/commands/objects.js object.sculpt) with the kernel's way of calling.
const TOOL_EDITS = [
	["Create a sculpt (or re-sculpt by id; any other object id: sculpted in place) from a recipe, or patch a sculpt by id with edits [{ set: partId, ...fields } | { add: part } | { remove: partId }].", "sculpt(recipe) makes a thing from a recipe written as a text; name | edits('[...]') patches one with edits [{ set: partId, ...fields } | { add: part } | { remove: partId }]."],
	["When you read the close-up, name what a photo of the real thing shows that yours lacks and add the biggest one. ", ""],
];
/**
 * The description of object.sculpt as src/commands/objects.js declares it, read from that file's text: importing the
 * file would bring the page's renderer into the sidecar (test/verify-package-agent-imports.mjs). Throws when the
 * declaration is no longer written as one quoted text after its id.
 */
export function sculptToolDescription(source) {
	const at = source.indexOf("mutation('object.sculpt'"), open = at < 0 ? -1 : source.indexOf("description: '", at);
	if (open < 0) throw new Error("human-kernel-shapes: src/commands/objects.js no longer declares object.sculpt's description as a quoted text");
	let text = "", i = open + "description: '".length;
	for (; i < source.length && source[i] !== "'"; i++) text += source[i] === "\\" ? source[++i] : source[i];
	if (i >= source.length) throw new Error("human-kernel-shapes: object.sculpt's description is not closed");
	return text;
}
let vocabulary = null;
/** What inspect("sculpt") answers: the Studio's description of its sculpt tool, then the build guide. */
export async function sculptVocabulary() {
	vocabulary ??= readFile(new URL("../../src/commands/objects.js", import.meta.url), "utf8").then(source => `${swap(sculptToolDescription(source), TOOL_EDITS, "sculpt tool's description")}\nGuide (build): ${BUILD_GUIDE}`);
	return vocabulary;
}
